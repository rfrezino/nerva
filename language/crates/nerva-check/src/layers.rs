/// `domain/invoice.nrv` -> `domain.invoice`
pub fn module_of(file: &str) -> String {
    file.trim_end_matches(".nrv").replace('/', ".")
}

pub const LAYERS: &[&str] = &["domain", "application", "usecase", "infra", "infrastructure", "delivery"];
pub const COMPOSITION: &str = "composition";
/// Test files live under `tests/`, mirroring the path of the file they test (ADR 0005). It is outside every layer and may import all of them.
pub const TESTS: &str = "tests";

/// Onion profile (RFC-005): the layer is the top-level directory. Files outside any layer directory are unlayered.
pub fn layer_of(module: &str) -> Option<&str> {
    let head = module.split('.').next()?;
    if module.contains('.') && (LAYERS.contains(&head) || head == COMPOSITION || head == TESTS) { Some(head) } else { None }
}

/// Inner layers have lower rank; an import is allowed when the target is not outside the source.
pub(crate) fn rank(layer: &str) -> usize {
    // composition is outside the layers; tests are outside composition, so nothing but tests may import a test file
    // `usecase` ranks with `application` (RFC-038 D2)
    let layer = match layer {
        "usecase" => "application",
        "infra" => "infrastructure",
        l => l,
    };
    LAYERS.iter().position(|l| *l == layer).unwrap_or(LAYERS.len() + if layer == TESTS { 2 } else { 1 })
}

/// The folder a declaration kind must live in; `None` for a kind that lives anywhere (RFC-038 D2).
pub fn folder_of(kind: nerva_parser::DeclKind) -> Option<&'static str> {
    match kind {
        nerva_parser::DeclKind::Usecase => Some("usecase"),
        nerva_parser::DeclKind::Infra => Some("infra"),
        nerva_parser::DeclKind::Class => None,
    }
}

/// Where `file` (`application/a/b.nrv`) moves to hold a declaration that belongs in `folder` (RFC-038 D2, D8):
/// a layer folder is replaced (`usecase/a/b.nrv`), a root or unknown folder is prefixed. `None` for a file under
/// `composition/` or `tests/`, which is never moved.
pub fn placement_target(file: &str, folder: &str) -> Option<String> {
    let (head, rest) = file.split_once('/').unwrap_or(("", file));
    if head == COMPOSITION || head == TESTS {
        return None;
    }
    Some(if LAYERS.contains(&head) { format!("{folder}/{rest}") } else { format!("{folder}/{file}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_folder_is_replaced_and_anything_else_is_prefixed() {
        assert_eq!(placement_target("infrastructure/greet.nrv", "usecase").as_deref(), Some("usecase/greet.nrv"));
        assert_eq!(placement_target("application/a/b.nrv", "usecase").as_deref(), Some("usecase/a/b.nrv"));
        assert_eq!(placement_target("loose.nrv", "usecase").as_deref(), Some("usecase/loose.nrv"));
        assert_eq!(placement_target("misc/x.nrv", "usecase").as_deref(), Some("usecase/misc/x.nrv"));
        assert_eq!(placement_target("infrastructure/db.nrv", "infra").as_deref(), Some("infra/db.nrv"));
        assert_eq!(placement_target("composition/main.nrv", "usecase"), None);
        assert_eq!(placement_target("tests/domain/x.nrv", "usecase"), None);
    }
}

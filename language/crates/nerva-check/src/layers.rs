/// `usecase/invoice.nrv` -> `usecase.invoice`
pub fn module_of(file: &str) -> String {
    strip_ext(file).replace('/', ".")
}

/// `usecase/invoice.nrv` -> `usecase/invoice`; a test file's `.nrvt` goes the same way (ADR 0010).
pub fn strip_ext(file: &str) -> &str {
    file.strip_suffix(".nrvt").or_else(|| file.strip_suffix(".nrv")).unwrap_or(file)
}

/// The mirror path of a tested file: `usecase/shop.nrv` -> `tests/usecase/shop.nrvt`.
pub fn test_path_of(def: &str) -> String {
    format!("{TESTS}/{}.nrvt", strip_ext(def))
}

pub const LAYERS: &[&str] = &["domain", "usecase", "infra", "host"];
pub const COMPOSITION: &str = "composition";
/// Test files live under `tests/`, mirroring the path of the file they test (ADR 0005). It is outside every layer and may import all of them.
pub const TESTS: &str = "tests";

/// Onion profile (RFC-005): the layer is the top-level directory. Files outside any layer directory are unlayered.
pub fn layer_of(module: &str) -> Option<&str> {
    let head = module.split('.').next()?;
    if module.contains('.') && (LAYERS.contains(&head) || head == COMPOSITION || head == TESTS) { Some(head) } else { None }
}

/// Inner layers have lower rank; an import is allowed when the target is not outside the source.
/// Composition and unknown folders follow the layers, and tests are outside composition, so nothing but tests may
/// import a test file.
pub(crate) fn rank(layer: &str) -> usize {
    match layer {
        "domain" => 0,
        "usecase" => 1,
        "infra" => 2,
        "host" => 3,
        TESTS => 5,
        _ => 4,
    }
}

/// The folder that replaced `file`'s top folder when that is one of the removed layer folders (`application` ->
/// `usecase`, `infrastructure` -> `infra`, `delivery` -> `host`); words E0614 only, it is not a move table.
pub fn old_folder(file: &str) -> Option<&'static str> {
    match file.split_once('/')?.0 {
        "application" => Some("usecase"),
        "infrastructure" => Some("infra"),
        "delivery" => Some("host"),
        _ => None,
    }
}

/// The folder a declaration kind must live in; `None` for a kind that lives anywhere (RFC-038 D2).
pub fn folder_of(kind: nerva_parser::DeclKind) -> Option<&'static str> {
    match kind {
        nerva_parser::DeclKind::Usecase => Some("usecase"),
        nerva_parser::DeclKind::Infra => Some("infra"),
        nerva_parser::DeclKind::Host => Some("host"),
        nerva_parser::DeclKind::Class => None,
    }
}

/// Where `file` (`misc/a/b.nrv`) moves to hold a declaration that belongs in `folder` (RFC-038 D2, D8):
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
        assert_eq!(placement_target("usecase/a/b.nrv", "infra").as_deref(), Some("infra/a/b.nrv"));
        assert_eq!(placement_target("loose.nrv", "usecase").as_deref(), Some("usecase/loose.nrv"));
        assert_eq!(placement_target("misc/x.nrv", "usecase").as_deref(), Some("usecase/misc/x.nrv"));
        assert_eq!(placement_target("composition/main.nrv", "usecase"), None);
        assert_eq!(placement_target("tests/usecase/x.nrvt", "usecase"), None);
    }

    #[test]
    fn test_files_use_the_nrvt_suffix() {
        assert_eq!(module_of("tests/usecase/shop.nrvt"), "tests.usecase.shop");
        assert_eq!(test_path_of("usecase/shop.nrv"), "tests/usecase/shop.nrvt");
        assert_eq!(layer_of("tests.usecase.shop"), Some("tests"));
    }

    #[test]
    fn layers_rank_inner_to_outer() {
        assert!(rank("domain") < rank("usecase") && rank("usecase") < rank("infra") && rank("infra") < rank("host"));
        assert!(rank("host") < rank(COMPOSITION) && rank(COMPOSITION) < rank(TESTS));
    }

    #[test]
    fn old_folders_name_their_replacement() {
        assert_eq!(old_folder("domain/a.nrv"), None);
        assert_eq!(old_folder("application/x/b.nrv"), Some("usecase"));
        assert_eq!(old_folder("infrastructure/c.nrv"), Some("infra"));
        assert_eq!(old_folder("delivery/d.nrv"), Some("host"));
        assert_eq!(old_folder("tests/application/b.nrvt"), None);
        assert_eq!(old_folder("usecase/a.nrv"), None);
        assert_eq!(old_folder("application.nrv"), None);
    }
}

/// `domain/invoice.nrv` -> `domain.invoice`
pub fn module_of(file: &str) -> String {
    file.trim_end_matches(".nrv").replace('/', ".")
}

pub const LAYERS: &[&str] = &["domain", "application", "usecase", "infra", "infrastructure", "host", "delivery"];
pub const COMPOSITION: &str = "composition";
/// Test files live under `tests/`, mirroring the path of the file they test (ADR 0005). It is outside every layer and may import all of them.
pub const TESTS: &str = "tests";

/// Onion profile (RFC-005): the layer is the top-level directory. Files outside any layer directory are unlayered.
pub fn layer_of(module: &str) -> Option<&str> {
    let head = module.split('.').next()?;
    if module.contains('.') && (LAYERS.contains(&head) || head == COMPOSITION || head == TESTS) { Some(head) } else { None }
}

/// Inner layers have lower rank; an import is allowed when the target is not outside the source.
/// `domain`, `application` and `usecase` are one business rank (RFC-038 D2); composition and unknown folders follow
/// the layers, and tests are outside composition, so nothing but tests may import a test file.
pub(crate) fn rank(layer: &str) -> usize {
    match layer {
        "domain" | "application" | "usecase" => 0,
        "infra" | "infrastructure" => 1,
        "delivery" | "host" => 2,
        TESTS => 4,
        _ => 3,
    }
}

/// `Some("usecase")` for a file in the old `domain/` or `application/` folder that holds types, enums and contracts
/// and no class of any kind: `nerva check` moves it to `usecase/` (RFC-038 D8, D9).
pub fn types_only_folder(file: &str, items: &[nerva_parser::Item]) -> Option<&'static str> {
    use nerva_parser::Item;
    if !matches!(layer_of(&module_of(file)), Some("domain" | "application")) {
        return None;
    }
    let decl = |i: &&Item| !matches!(i, Item::Import(_) | Item::TestFor(_));
    let types = |i: &Item| matches!(i, Item::Type(_) | Item::Record(_) | Item::Contract(_));
    (items.iter().filter(decl).next().is_some() && items.iter().filter(decl).all(|i| types(i))).then_some("usecase")
}

/// The first declared type or contract of a file: its name and position, for the diagnostic.
pub fn first_declared(items: &[nerva_parser::Item]) -> Option<(&str, nerva_parser::Pos)> {
    use nerva_parser::Item;
    items.iter().find_map(|i| match i {
        Item::Type(d) => Some((d.name.as_str(), d.pos)),
        Item::Record(d) => Some((d.name.as_str(), d.pos)),
        Item::Contract(d) => Some((d.name.as_str(), d.pos)),
        _ => None,
    })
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
        assert_eq!(placement_target("delivery/x.nrv", "host").as_deref(), Some("host/x.nrv"));
        assert_eq!(placement_target("composition/main.nrv", "usecase"), None);
        assert_eq!(placement_target("tests/domain/x.nrv", "usecase"), None);
        assert_eq!(placement_target("domain/x.nrv", "usecase").as_deref(), Some("usecase/x.nrv"));
    }

    #[test]
    fn domain_application_and_usecase_share_a_rank() {
        assert!(rank("domain") == rank("application") && rank("application") == rank("usecase"));
        assert!(rank("usecase") < rank("infra") && rank("infra") == rank("infrastructure") && rank("infra") < rank("delivery"));
        assert!(rank("host") == rank("delivery"));
        assert!(rank("delivery") < rank(COMPOSITION) && rank(COMPOSITION) < rank(TESTS));
    }
}

/// `domain/invoice.nrv` -> `domain.invoice`
pub fn module_of(file: &str) -> String {
    file.trim_end_matches(".nrv").replace('/', ".")
}

pub const LAYERS: &[&str] = &["domain", "application", "usecase", "infrastructure", "delivery"];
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
    let layer = if layer == "usecase" { "application" } else { layer };
    LAYERS.iter().position(|l| *l == layer).unwrap_or(LAYERS.len() + if layer == TESTS { 2 } else { 1 })
}

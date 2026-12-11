//! Type and effect checker. Effects (RFC-001): a fn may only call what its `needs` grants;
//! a test may only call capabilities it has `bind`-ed. Capability granularity is provisional:
//! one capability per name in `CAPS` (see RFC-001 Unresolved).
pub mod graph;
mod checker;
mod layers;
mod lint;
mod structure;
mod refs;
mod ty;

pub use checker::{check, check_refs};
pub use refs::{Decl, Refs, Site};
pub use layers::{first_declared, folder_of, types_only_folder, layer_of, module_of, placement_target, COMPOSITION, LAYERS, TESTS};
pub use structure::{package_exports, structure};
pub use ty::{has_double, provider, Sig, Ty, CAPS};

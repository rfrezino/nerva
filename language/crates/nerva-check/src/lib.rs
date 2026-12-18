//! Type and effect checker. Effects (RFC-001): a fn may only call what its `needs` grants;
//! a test may only call capabilities it has `bind`-ed. Capability granularity is provisional:
//! one capability per name in `CAPS` (see RFC-001 Unresolved).
pub mod graph;
mod checker;
mod hygiene;
mod layers;
mod lint;
pub use lint::snake_case;
mod slots;
mod structure;
mod refs;
mod ty;

pub use checker::{check, check_refs};
pub use hygiene::hygiene;
pub use refs::{Decl, Refs, Site};
pub use layers::{folder_of, layer_of, module_of, old_folder, placement_target, strip_ext, test_path_of, COMPOSITION, LAYERS, TESTS};
pub use slots::{signature, slots, usecase_signatures, Slot};
pub use structure::{package_exports, structure};
pub use ty::{has_double, provider, Sig, Ty, CAPS, RAW_ENV};

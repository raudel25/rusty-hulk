mod hulk_semantic_check;
mod semantic_context;
mod semantic_visitor;

pub use hulk_semantic_check::{main_type, semantic_check};
pub use semantic_context::sematic_error::SemanticError;
/// Names of the builtin types, functions and methods, shared with the backends.
pub mod builtins {
    pub use super::semantic_context::hulk_pre_defined::*;
    pub use super::semantic_visitor::type_inference::{BASE_FUNCTION, SELF_VARIABLE};
}

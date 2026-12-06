mod hulk_semantic_check;
mod semantic_context;
mod semantic_visitor;

pub use hulk_semantic_check::{main_type, semantic_check};
pub use semantic_context::sematic_error::SemanticError;
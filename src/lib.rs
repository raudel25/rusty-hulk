// The AST and the parser live in the hulk_syntax crate.
pub use hulk_syntax::{hulk_ast, hulk_parser};

pub mod hulk_backend;
pub mod hulk_cil;
pub mod hulk_cli;
pub mod hulk_fmt;
pub mod hulk_interpreter;
pub mod hulk_lsp;
pub mod hulk_macros;
pub mod hulk_mips;
pub mod hulk_native;
pub mod hulk_semantic_check;
pub mod hulk_visitor;

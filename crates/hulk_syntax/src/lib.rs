//! The AST and the parser of HULK, in their own crate: the generated parser is
//! large (about 40 MB of Rust), and here it is only compiled when the grammar
//! or the AST change, never again for the tests or the rest of the compiler.

pub mod hulk_ast;
pub mod hulk_parser;

lalrpop_util::lalrpop_mod!(grammar, "/hulk_parser/grammar.rs");

mod helper;

pub use helper::*;

use self::grammar::ProgramParser;
use crate::hulk_ast::Node;

pub fn parse_input(input: &str) -> Result<Vec<Node>, String> {
    let parser = ProgramParser::new();
    parser
        .parse(input)
        .map_err(|e| format!("Error de parsing: {:?}", e))
}

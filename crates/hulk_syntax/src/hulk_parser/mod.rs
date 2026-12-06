lalrpop_util::lalrpop_mod!(grammar, "/hulk_parser/grammar.rs");

mod helper;
mod custom_parse_error;

use lalrpop_util::ParseError;
pub use helper::*;
pub use custom_parse_error::{CustomParseError};

use self::grammar::{ProgramParser, Token};
use crate::hulk_ast::{Node, Span};

pub fn parse_input(input: &str) -> Result<Vec<Node>, Vec<CustomParseError>> {
    let parser = ProgramParser::new();
    
    let mut errors = Vec::new();
    let program_ast = parser.parse(&mut errors, input).map_err(|e|{
        errors.push(map_parser_error(e));

        errors.clone()
    })?;
    
    if errors.is_empty() {
        Ok(program_ast)
    } else {
        Err(errors)
    }
}

fn map_parser_error(e:ParseError<usize, Token<'_>, &'static str>)-> CustomParseError {
    match e {
        ParseError::ExtraToken { token } => {
            CustomParseError {
                span: Span {
                    start: token.0,
                    end: token.2,
                },
                message: format!("Unexpected token: {}", token.1),
            }
        }
        ParseError::InvalidToken { location } => {
            CustomParseError {
                span: Span {
                    start: location,
                    end: location + 1,
                },
                message: "Invalid token".to_string(),
            }
        },
        ParseError::UnrecognizedEof { location, expected } => {
            CustomParseError {
                span: Span {
                    start: location,
                    end: location,
                },
                message: format!(
                    "Unexpected end of file. Expected one of: {}",
                    expected.join(", ")
                ),
            }
        }
        ParseError::UnrecognizedToken { token, expected } => {
            CustomParseError {
                span: Span {
                    start: token.0,
                    end: token.2,
                },
                message: format!(
                    "Unexpected token '{}'. Expected one of: {}",
                    token.1,
                    expected.join(", ")
                ),
            }
        },
        ParseError::User { error } => {
            CustomParseError {
                span: Span::default(),
                message: error.to_string(),
            }
        }
    }
}
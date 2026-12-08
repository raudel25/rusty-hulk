//! The formatter of `hulk fmt` and of the language server: it prints the AST
//! of a program in one style, with the comments of the source.
//!
//! It only formats programs without parser errors, and it checks its own
//! output: the formatted program must parse to the same AST and keep the same
//! comments, or the source is left as it is.

mod doc;
mod printer;

pub use doc::Indent;

use crate::hulk_ast::Node;
use crate::hulk_parser::{self, CustomParseError};

#[derive(Debug)]
pub enum FormatError {
    /// The program has parser errors.
    Parse(Vec<CustomParseError>),
    /// The formatted program would not mean the same; a bug of the formatter.
    Internal(String),
}

/// A comment of the source, `// ...` or `/* ... */`.
#[derive(Debug, Clone)]
pub struct Comment {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// The source of a program in the style of the formatter, indented with four
/// spaces.
pub fn format(source: &str) -> Result<String, FormatError> {
    format_with(source, &Indent::default())
}

/// The source of a program in the style of the formatter, with the given
/// indentation.
pub fn format_with(source: &str, indent: &Indent) -> Result<String, FormatError> {
    let program = hulk_parser::parse_input(source).map_err(FormatError::Parse)?;
    let comments = comments(source);

    let doc = printer::Printer::new(source, &comments).program(&program);
    let formatted = doc::render(&doc, indent);

    check(&program, &comments, &formatted)?;
    Ok(formatted)
}

fn check(program: &[Node], comments: &[Comment], formatted: &str) -> Result<(), FormatError> {
    let reparsed = hulk_parser::parse_input(formatted).map_err(|errors| {
        FormatError::Internal(format!(
            "The formatted program does not parse: {}",
            errors
                .iter()
                .map(|e| e.message.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ))
    })?;
    if without_spans(&format!("{:?}", reparsed)) != without_spans(&format!("{:?}", program)) {
        return Err(FormatError::Internal(
            "The formatted program is not the same program".to_string(),
        ));
    }

    let texts = |comments: &[Comment]| comments.iter().map(|c| c.text.clone()).collect::<Vec<_>>();
    if texts(&self::comments(formatted)) != texts(comments) {
        return Err(FormatError::Internal(
            "The formatted program lost or moved comments".to_string(),
        ));
    }
    Ok(())
}

/// The debug text of an AST without its spans, which change with the layout.
fn without_spans(debug: &str) -> String {
    let mut out = String::with_capacity(debug.len());
    let mut rest = debug;
    while let Some(i) = rest.find("Span { start: ") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find('}').map_or(rest.len(), |j| j + 1);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The comments of a source, in order. Strings are skipped, so `"//"` is not
/// a comment.
pub fn comments(source: &str) -> Vec<Comment> {
    let bytes = source.as_bytes();
    let mut comments = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            quote @ (b'"' | b'\'') => {
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                let start = i;
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                comments.push(Comment {
                    start,
                    end: i,
                    text: source[start..i].trim_end().to_string(),
                });
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let start = i;
                i = match source[i + 2..].find("*/") {
                    Some(j) => i + 2 + j + 2,
                    None => bytes.len(),
                };
                comments.push(Comment {
                    start,
                    end: i,
                    text: source[start..i].to_string(),
                });
            }
            _ => i += 1,
        }
    }
    comments
}

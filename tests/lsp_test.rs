//! The language server of `hulk lsp`: positions in UTF-16, the diagnostics of
//! a program, and a session with the binary over stdin and stdout.

use rusty_hulk::hulk_ast::Span;
use rusty_hulk::hulk_lsp::{diagnostics, offset_to_position, span_to_range};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn position(text: &str, offset: usize) -> (u32, u32) {
    let p = offset_to_position(text, offset);
    (p.line, p.character)
}

#[test]
fn positions_in_ascii() {
    let text = "let x = 1 in\n  print(x);";
    assert_eq!(position(text, 0), (0, 0));
    assert_eq!(position(text, 4), (0, 4));
    assert_eq!(position(text, 13), (1, 0));
    assert_eq!(position(text, 15), (1, 2));
}

#[test]
fn positions_after_crlf() {
    let text = "print(1);\r\nprint(2);";
    assert_eq!(position(text, 11), (1, 0));
    assert_eq!(position(text, 17), (1, 6));
}

#[test]
fn positions_count_utf16_units() {
    // é is 2 bytes and 1 unit; 😀 is 4 bytes and 2 units.
    let text = "print(\"é😀\" @ x);";
    let x = text.find('x').unwrap();
    assert_eq!(position(text, x), (0, 14));
}

#[test]
fn positions_past_the_end() {
    assert_eq!(position("ab\nc", 100), (1, 1));
}

#[test]
fn an_empty_span_covers_one_character() {
    let range = span_to_range("print(1);", &Span::new(0, 0));
    assert_eq!((range.start.character, range.end.character), (0, 1));
}

#[test]
fn a_parser_error_is_reported_with_its_range() {
    let text = "print(1 +);";
    let errors = diagnostics(text);
    assert!(!errors.is_empty());
    let range = errors[0].range;
    assert_eq!(errors[0].message, "Expected right expression");
    assert_eq!((range.start.line, range.start.character), (0, 6));
    assert_eq!((range.end.line, range.end.character), (0, 9));
}

#[test]
fn a_semantic_error_is_reported_with_its_message() {
    let errors = diagnostics("function f(x: Number) => x;\nf(\"a\");");
    let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        vec!["Argument x of function f must be Number, got String"]
    );
    assert_eq!(errors[0].range.start.line, 1);
}

#[test]
fn a_valid_program_has_no_diagnostics() {
    let text = "
        type Point(x: Number, y: Number) { x = x; y = y; norm() => sqrt(self.x ^ 2 + self.y ^ 2); }
        let p = new Point(3, 4) in print(p.norm());
    ";
    assert!(diagnostics(text).is_empty());
}

fn send(stdin: &mut impl Write, message: &str) {
    write!(stdin, "Content-Length: {}\r\n\r\n{}", message.len(), message).unwrap();
    stdin.flush().unwrap();
}

fn receive(stdout: &mut impl BufRead) -> String {
    let mut length = 0;
    loop {
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            length = value.parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    stdout.read_exact(&mut body).unwrap();
    String::from_utf8(body).unwrap()
}

#[test]
fn the_server_publishes_diagnostics_and_formats() {
    let mut server = Command::new(env!("CARGO_BIN_EXE_hulk"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());

    send(&mut stdin, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#);
    assert!(receive(&mut stdout).contains("\"textDocumentSync\""));
    send(&mut stdin, r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#);

    send(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///a.hulk","languageId":"hulk","version":1,"text":"print(1 +);"}}}"#,
    );
    let published = receive(&mut stdout);
    assert!(published.contains("textDocument/publishDiagnostics"));
    assert!(published.contains("Expected right expression"));

    send(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///a.hulk","version":2},"contentChanges":[{"text":"print(1);"}]}}"#,
    );
    assert!(receive(&mut stdout).contains("\"diagnostics\":[]"));

    send(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///a.hulk","version":3},"contentChanges":[{"text":"print( 1+2 );"}]}}"#,
    );
    receive(&mut stdout);
    send(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///a.hulk"},"options":{"tabSize":4,"insertSpaces":true}}}"#,
    );
    let formatting = receive(&mut stdout);
    assert!(formatting.contains("\"id\":3"));
    assert!(formatting.contains("\"newText\":\"print(1 + 2);\\n\""));

    // The indentation of the editor.
    send(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///a.hulk","version":4},"contentChanges":[{"text":"{ print(1); };"}]}}"#,
    );
    receive(&mut stdout);
    send(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///a.hulk"},"options":{"tabSize":2,"insertSpaces":true}}}"#,
    );
    assert!(receive(&mut stdout).contains("\"newText\":\"{\\n  print(1);\\n};\\n\""));

    send(&mut stdin, r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#);
    assert!(receive(&mut stdout).contains("\"id\":2"));
    send(&mut stdin, r#"{"jsonrpc":"2.0","method":"exit"}"#);

    assert!(server.wait().unwrap().success());
}

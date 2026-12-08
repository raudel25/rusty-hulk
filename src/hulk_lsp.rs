//! The language server of `hulk lsp`: it speaks the Language Server Protocol
//! over stdin and stdout, publishes the parser and semantic errors of the
//! open documents while they are edited, and formats them.

use crate::hulk_ast::Span;
use crate::hulk_fmt::Indent;
use crate::{hulk_fmt, hulk_parser, hulk_semantic_check};
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    PublishDiagnostics,
};
use lsp_types::request::{Formatting, Request as _};
use lsp_types::{
    Diagnostic, DiagnosticSeverity, DocumentFormattingParams, FormattingOptions, InitializeParams,
    OneOf, Position,
    PublishDiagnosticsParams, Range, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, TextEdit, Uri,
};
use std::collections::HashMap;
use std::panic;

/// Runs the server until the client asks it to shut down.
pub fn hulk_lsp() -> bool {
    let (connection, io_threads) = Connection::stdio();

    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        document_formatting_provider: Some(OneOf::Left(true)),
        ..ServerCapabilities::default()
    };
    let result = connection
        .initialize(serde_json::to_value(capabilities).unwrap())
        .and_then(|params| {
            let _: InitializeParams = serde_json::from_value(params).unwrap_or_default();
            main_loop(&connection)
        });

    // The writer thread stops when the connection, its sender, is dropped.
    drop(connection);
    let joined = io_threads.join();

    match result.map_err(|e| e.to_string()).and(joined.map_err(|e| e.to_string())) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("Language server error: {}", e);
            false
        }
    }
}

fn main_loop(connection: &Connection) -> Result<(), lsp_server::ProtocolError> {
    // The text of the open documents, for formatting.
    let mut documents: HashMap<Uri, String> = HashMap::new();

    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    return Ok(());
                }
                let response = handle_request(&documents, request);
                let _ = connection.sender.send(Message::Response(response));
            }
            Message::Notification(notification) => {
                handle_notification(connection, &mut documents, notification)
            }
            Message::Response(_) => {}
        }
    }
    Ok(())
}

fn handle_request(documents: &HashMap<Uri, String>, request: Request) -> Response {
    if request.method != Formatting::METHOD {
        return Response::new_err(
            request.id,
            ErrorCode::MethodNotFound as i32,
            format!("Unknown request {}", request.method),
        );
    }
    let id = request.id.clone();
    let edits = request
        .extract::<DocumentFormattingParams>(Formatting::METHOD)
        .ok()
        .and_then(|(_, params)| {
            let text = documents.get(&params.text_document.uri)?;
            format_edits(text, &indent(&params.options))
        });
    Response::new_ok(id, edits)
}

/// The indentation of the editor: its tab size, in spaces or with tabs.
fn indent(options: &FormattingOptions) -> Indent {
    let size = (options.tab_size as usize).clamp(1, 16);
    if options.insert_spaces {
        Indent::spaces(size)
    } else {
        Indent::tab(size)
    }
}

/// The edit that formats a document: none when it is formatted, or when it
/// has parser errors, which the diagnostics show.
pub fn format_edits(text: &str, indent: &Indent) -> Option<Vec<TextEdit>> {
    let formatted = panic::catch_unwind(|| hulk_fmt::format_with(text, indent)).ok()?.ok()?;
    if formatted == text {
        return Some(Vec::new());
    }
    let range = Range::new(Position::new(0, 0), offset_to_position(text, text.len()));
    Some(vec![TextEdit::new(range, formatted)])
}

fn handle_notification(
    connection: &Connection,
    documents: &mut HashMap<Uri, String>,
    notification: Notification,
) {
    let (uri, text) = match notification.method.as_str() {
        DidOpenTextDocument::METHOD => {
            let Ok(params) = notification.extract::<lsp_types::DidOpenTextDocumentParams>(
                DidOpenTextDocument::METHOD,
            ) else {
                return;
            };
            (params.text_document.uri, Some(params.text_document.text))
        }
        DidChangeTextDocument::METHOD => {
            let Ok(mut params) = notification.extract::<lsp_types::DidChangeTextDocumentParams>(
                DidChangeTextDocument::METHOD,
            ) else {
                return;
            };
            let Some(change) = params.content_changes.pop() else {
                return;
            };
            (params.text_document.uri, Some(change.text))
        }
        DidCloseTextDocument::METHOD => {
            let Ok(params) = notification.extract::<lsp_types::DidCloseTextDocumentParams>(
                DidCloseTextDocument::METHOD,
            ) else {
                return;
            };
            (params.text_document.uri, None)
        }
        _ => return,
    };

    let diagnostics = text.as_deref().map(diagnostics).unwrap_or_default();
    match text {
        Some(text) => documents.insert(uri.clone(), text),
        None => documents.remove(&uri),
    };
    publish(connection, uri, diagnostics);
}

fn publish(connection: &Connection, uri: Uri, diagnostics: Vec<Diagnostic>) {
    let params = PublishDiagnosticsParams {
        uri,
        diagnostics,
        version: None,
    };
    let notification = Notification::new(PublishDiagnostics::METHOD.to_string(), params);
    let _ = connection.sender.send(Message::Notification(notification));
}

/// The errors of a program: the parser errors, or the semantic errors when it
/// parses. A program the compiler panics with gets one error at its start, so
/// a half written program never stops the server.
pub fn diagnostics(text: &str) -> Vec<Diagnostic> {
    let errors = panic::catch_unwind(|| match hulk_parser::parse_input(text) {
        Err(errors) => errors
            .into_iter()
            .map(|error| (error.message, error.span))
            .collect(),
        Ok(program) => match hulk_semantic_check::check(&program) {
            Err(errors) => errors
                .into_iter()
                .map(|error| (error.message, error.span))
                .collect(),
            Ok(_) => Vec::new(),
        },
    })
    .unwrap_or_else(|_| {
        vec![(
            "The compiler failed checking this program".to_string(),
            Span::default(),
        )]
    });

    errors
        .into_iter()
        .map(|(message, span)| Diagnostic {
            range: span_to_range(text, &span),
            severity: Some(DiagnosticSeverity::ERROR),
            source: Some("hulk".to_string()),
            message,
            ..Diagnostic::default()
        })
        .collect()
}

/// The range of a span; an empty span covers the character after it, so the
/// editor can show it.
pub fn span_to_range(text: &str, span: &Span) -> Range {
    let start = offset_to_position(text, span.start);
    let end = if span.end > span.start {
        offset_to_position(text, span.end)
    } else {
        Position::new(start.line, start.character + 1)
    };
    Range::new(start, end)
}

/// The position of a byte offset, with the column in UTF-16 code units as the
/// protocol counts them.
pub fn offset_to_position(text: &str, offset: usize) -> Position {
    let mut line = 0;
    let mut character = 0;

    for (i, ch) in text.char_indices() {
        if i >= offset {
            break;
        }

        if ch == '\n' {
            line += 1;
            character = 0;
        } else {
            character += ch.len_utf16() as u32;
        }
    }

    Position::new(line, character)
}

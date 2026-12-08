//! The language server of `hulk lsp`: it speaks the Language Server Protocol
//! over stdin and stdout and publishes the parser and semantic errors of the
//! open documents while they are edited.

use crate::hulk_ast::Span;
use crate::{hulk_parser, hulk_semantic_check};
use lsp_server::{Connection, Message, Notification};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    PublishDiagnostics,
};
use lsp_types::{
    Diagnostic, DiagnosticSeverity, InitializeParams, Position, PublishDiagnosticsParams, Range,
    ServerCapabilities, TextDocumentSyncCapability, TextDocumentSyncKind, Uri,
};
use std::panic;

/// Runs the server until the client asks it to shut down.
pub fn hulk_lsp() -> bool {
    let (connection, io_threads) = Connection::stdio();

    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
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
    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    return Ok(());
                }
            }
            Message::Notification(notification) => handle_notification(connection, notification),
            Message::Response(_) => {}
        }
    }
    Ok(())
}

fn handle_notification(connection: &Connection, notification: Notification) {
    // Every change sends the whole text, so the server keeps no documents.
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

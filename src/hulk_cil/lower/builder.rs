use crate::hulk_ast::Span;
use crate::hulk_cil::ir::{Function, Instr, InstrKind};

/// Where a HULK variable lives: in a local, or in a cell shared with the
/// lambdas that capture it.
#[derive(Clone)]
pub enum Binding {
    Value(String),
    Cell(String),
}

impl Binding {
    pub fn local(&self) -> &String {
        match self {
            Binding::Value(local) | Binding::Cell(local) => local,
        }
    }
}

/// Builds one CIL function: its locals, labels and instructions, and the
/// scopes of the HULK variables it binds.
pub struct FnBuilder {
    name: String,
    params: Vec<String>,
    locals: Vec<String>,
    body: Vec<Instr>,
    temps: usize,
    labels: usize,
    variables: usize,
    scopes: Vec<(String, Binding)>,
    /// The type whose properties `self.x` refers to, in methods and their
    /// lambdas.
    pub owner: Option<String>,
}

impl FnBuilder {
    pub fn new(name: String, owner: Option<String>) -> Self {
        Self {
            name,
            params: vec![],
            locals: vec![],
            body: vec![],
            temps: 0,
            labels: 0,
            variables: 0,
            scopes: vec![],
            owner,
        }
    }

    pub fn param(&mut self, name: &str) -> String {
        let local = self.unique(name);
        self.params.push(local.clone());
        local
    }

    /// A parameter with a fixed name, like `self`.
    pub fn named_param(&mut self, name: &str) -> String {
        self.params.push(name.to_string());
        name.to_string()
    }

    pub fn temp(&mut self) -> String {
        let local = format!("t{}", self.temps);
        self.temps += 1;
        self.locals.push(local.clone());
        local
    }

    /// A local for a HULK variable, renamed so variables that hide others
    /// get their own.
    pub fn variable(&mut self, name: &str) -> String {
        let local = self.unique(name);
        self.locals.push(local.clone());
        local
    }

    fn unique(&mut self, name: &str) -> String {
        let local = format!("{}_{}", name, self.variables);
        self.variables += 1;
        local
    }

    pub fn label(&mut self) -> String {
        let label = format!("L{}", self.labels);
        self.labels += 1;
        label
    }

    pub fn emit(&mut self, kind: InstrKind) {
        self.body.push(Instr { kind, span: None });
    }

    pub fn emit_at(&mut self, kind: InstrKind, span: &Span) {
        self.body.push(Instr {
            kind,
            span: Some(span.clone()),
        });
    }

    pub fn bind(&mut self, name: &str, binding: Binding) {
        self.scopes.push((name.to_string(), binding));
    }

    pub fn lookup(&self, name: &str) -> Option<&Binding> {
        self.scopes
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, binding)| binding)
    }

    pub fn mark(&self) -> usize {
        self.scopes.len()
    }

    pub fn restore(&mut self, mark: usize) {
        self.scopes.truncate(mark);
    }

    pub fn finish(self) -> Function {
        Function {
            name: self.name,
            params: self.params,
            locals: self.locals,
            body: self.body,
        }
    }
}

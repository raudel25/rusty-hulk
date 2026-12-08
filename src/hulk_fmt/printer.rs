//! The AST as a document. The parser drops the parentheses, so they are put
//! back where the precedence needs them, and the comments, which the lexer
//! skips, are put back between the declarations, instructions and members
//! they were among.

use super::doc::{concat, group, join, nest, text, Doc};
use super::Comment;
use crate::hulk_ast::{
    BinaryOp, DecFunc, DecProtocol, DecType, DecVar, Expr, ImpType, MacroParam, MacroParamKind,
    MatchCase, Node, Pattern, Span, UnaryOp,
};

// Precedence levels, from the grammar: an operand of a level needs
// parentheses when its expression has a lower level.
const EXPR: u8 = 0; // let, if, while, for, lambdas, :=, as
const CONCAT: u8 = 1; // @ @@
const OR: u8 = 2; // |
const AND: u8 = 3; // &
const NOT: u8 = 4; // !
const COMPARE: u8 = 5; // == != < <= > >=, is
const ADD: u8 = 6; // + -
const MULTIPLY: u8 = 7; // * /
const NEGATE: u8 = 8; // unary -
const POWER: u8 = 9; // ^ %
const ATOM: u8 = 10;

fn level(expr: &Expr) -> u8 {
    match expr {
        Expr::Lambda { .. }
        | Expr::Let { .. }
        | Expr::Assign { .. }
        | Expr::While { .. }
        | Expr::For { .. }
        | Expr::IfElse { .. }
        | Expr::As { .. } => EXPR,
        Expr::BinaryOp { op, .. } => binary_level(op),
        Expr::UnaryOp { op: UnaryOp::Not, .. } => NOT,
        Expr::UnaryOp { op: UnaryOp::Negate, .. } => NEGATE,
        Expr::Is { .. } => COMPARE,
        _ => ATOM,
    }
}

fn binary_level(op: &BinaryOp) -> u8 {
    match op {
        BinaryOp::Concat | BinaryOp::SpaceConcat => CONCAT,
        BinaryOp::Or => OR,
        BinaryOp::And => AND,
        BinaryOp::Equal
        | BinaryOp::NotEqual
        | BinaryOp::Less
        | BinaryOp::LessEqual
        | BinaryOp::Greater
        | BinaryOp::GreaterEqual => COMPARE,
        BinaryOp::Add | BinaryOp::Subtract => ADD,
        BinaryOp::Multiply | BinaryOp::Divide => MULTIPLY,
        BinaryOp::Power | BinaryOp::Modulus => POWER,
    }
}

/// The levels of the operands of a binary operator.
fn operand_levels(op: &BinaryOp) -> (u8, u8) {
    match binary_level(op) {
        // Comparisons do not chain.
        COMPARE => (ADD, ADD),
        // The right operand of ^ and % is an atom, or a negated one.
        POWER => (POWER, ATOM),
        level => (level, level + 1),
    }
}

fn binary_symbol(op: &BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Subtract => "-",
        BinaryOp::Multiply => "*",
        BinaryOp::Divide => "/",
        BinaryOp::Power => "^",
        BinaryOp::Modulus => "%",
        BinaryOp::Equal => "==",
        BinaryOp::NotEqual => "!=",
        BinaryOp::Less => "<",
        BinaryOp::LessEqual => "<=",
        BinaryOp::Greater => ">",
        BinaryOp::GreaterEqual => ">=",
        BinaryOp::Concat => "@",
        BinaryOp::SpaceConcat => "@@",
        BinaryOp::And => "&",
        BinaryOp::Or => "|",
    }
}

/// let, while, for and if extend as far to the right as they can, so they can
/// be the last operand of an operator without parentheses.
fn is_keyword(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Let { .. } | Expr::While { .. } | Expr::For { .. } | Expr::IfElse { .. }
    )
}

fn is_block(expr: &Expr) -> bool {
    matches!(expr, Expr::Block { .. })
}

/// Whether only the last of the elements of a list has a block, as in
/// `f(x, (y) => { ... })`: then the list hugs it instead of breaking.
fn hugs(items: &[Doc]) -> bool {
    match items.split_last() {
        Some((last, rest)) => last.has_hard_line() && rest.iter().all(|i| !i.has_hard_line()),
        None => false,
    }
}

/// What a sequence of lines (the program, a block, a type...) is made of.
enum Item<'a> {
    Node(&'a Node),
    /// A method: a function without `function`.
    Method(&'a Node),
    Instruction(&'a Expr),
    Property(&'a (DecVar, Expr)),
    Signature(&'a DecFunc),
    Case(&'a MatchCase),
}

impl Item<'_> {
    fn span(&self) -> Span {
        match self {
            Item::Node(node) | Item::Method(node) => (*node).clone().span(),
            Item::Instruction(expr) => expr.span(),
            Item::Property((var, value)) => Span::new(var.span().start, value.span().end),
            Item::Signature(signature) => signature.span(),
            Item::Case(case) => case.span.clone(),
        }
    }
}

pub struct Printer<'a> {
    source: &'a str,
    comments: &'a [Comment],
    /// The first comment not printed yet.
    next: usize,
    /// Where the last line printed ends in the source, to keep blank lines.
    last_end: usize,
}

impl<'a> Printer<'a> {
    pub fn new(source: &'a str, comments: &'a [Comment]) -> Self {
        Self {
            source,
            comments,
            next: 0,
            last_end: 0,
        }
    }

    pub fn program(&mut self, program: &[Node]) -> Doc {
        let items = program.iter().map(Item::Node).collect();
        self.sequence(items, self.source.len())
    }

    /// The items on lines of their own, with the comments before them, a
    /// comment after one on its line, and one blank line where the source had
    /// any. The comments left before `end` go after the last item.
    fn sequence(&mut self, items: Vec<Item>, end: usize) -> Doc {
        let mut lines: Vec<Doc> = Vec::new();

        for item in items {
            let span = item.span();
            while let Some(comment) = self.comment_before(span.start) {
                self.push_line(&mut lines, text(comment.text.clone()), comment.start, comment.end);
            }

            // Before the item, whose own lines move `last_end`.
            let blank = !lines.is_empty() && self.blank_line_between(self.last_end, span.start);
            let doc = self.item(&item);
            if blank {
                lines.push(text(""));
            }
            lines.push(doc);
            self.last_end = span.end;

            if let Some(comment) = self.comments.get(self.next) {
                if comment.start >= span.end && !self.source[span.end..comment.start].contains('\n') {
                    let last = lines.pop().unwrap();
                    lines.push(concat(vec![last, text(" "), text(comment.text.clone())]));
                    self.last_end = comment.end;
                    self.next += 1;
                }
            }
        }

        while let Some(comment) = self.comment_before(end) {
            self.push_line(&mut lines, text(comment.text.clone()), comment.start, comment.end);
        }

        join(lines, Doc::HardLine)
    }

    fn comment_before(&mut self, position: usize) -> Option<&'a Comment> {
        let comment = self.comments.get(self.next).filter(|c| c.start < position)?;
        self.next += 1;
        Some(comment)
    }

    fn push_line(&mut self, lines: &mut Vec<Doc>, doc: Doc, start: usize, end: usize) {
        if !lines.is_empty() && self.blank_line_between(self.last_end, start) {
            lines.push(text(""));
        }
        lines.push(doc);
        self.last_end = self.last_end.max(end);
    }

    fn blank_line_between(&self, start: usize, end: usize) -> bool {
        if start >= end {
            return false;
        }
        let mut newlines = 0;
        for ch in self.source[start..end].chars() {
            if ch == '\n' {
                newlines += 1;
                if newlines >= 2 {
                    return true;
                }
            } else if !ch.is_whitespace() {
                newlines = 0;
            }
        }
        false
    }

    /// `{`, the items, and `}`; `{}` when there is nothing inside.
    fn braces(&mut self, items: Vec<Item>, span: &Span) -> Doc {
        let has_comments = self
            .comments
            .get(self.next)
            .is_some_and(|c| c.start < span.end);
        if items.is_empty() && !has_comments {
            return text("{}");
        }
        self.last_end = span.start;
        let inner = self.sequence(items, span.end);
        concat(vec![text("{"), nest(concat(vec![Doc::HardLine, inner])), Doc::HardLine, text("}")])
    }

    fn item(&mut self, item: &Item) -> Doc {
        match item {
            Item::Node(node) => self.node(node),
            Item::Method(Node::Function { d, body, .. }) => {
                let header = self.signature(d);
                self.body(header, body)
            }
            Item::Method(node) => self.node(node),
            Item::Instruction(expr) => concat(vec![self.expr(expr, EXPR, true), text(";")]),
            Item::Property((var, value)) => concat(vec![
                self.dec_var(var),
                text(" = "),
                self.expr(value, EXPR, true),
                text(";"),
            ]),
            Item::Signature(signature) => concat(vec![self.signature(signature), text(";")]),
            Item::Case(case) => self.case(case),
        }
    }

    fn node(&mut self, node: &Node) -> Doc {
        match node {
            // The main expression.
            Node::Expression(expr) => concat(vec![self.expr(expr, EXPR, true), text(";")]),
            Node::Function { d, body, .. } => {
                let header = concat(vec![text("function "), self.signature(d)]);
                self.body(header, body)
            }
            Node::Type {
                d,
                properties,
                functions,
                span,
            } => {
                let header = self.type_header(d);
                // The parser keeps properties and methods apart: their spans
                // give back the order of the source.
                let mut members: Vec<Item> = properties
                    .iter()
                    .map(Item::Property)
                    .chain(functions.iter().map(Item::Method))
                    .collect();
                members.sort_by_key(|member| member.span().start);
                concat(vec![header, text(" "), self.braces(members, span)])
            }
            Node::Protocol { d, functions, span } => {
                let header = match d {
                    DecProtocol::WithExtends {
                        name, extends_name, ..
                    } => format!("protocol {} extends {}", name, extends_name),
                    DecProtocol::NoExtends { name, .. } => format!("protocol {}", name),
                };
                let items = functions.iter().map(Item::Signature).collect();
                concat(vec![text(header), text(" "), self.braces(items, span)])
            }
            Node::Macro {
                name,
                params,
                return_type,
                body,
                ..
            } => {
                let params: Vec<Doc> = params.iter().map(|p| self.macro_param(p)).collect();
                let mut header = vec![text("def "), text(name.clone()), self.list("(", params, ")")];
                if let Some(t) = return_type {
                    header.push(text(": "));
                    header.push(self.imp_type(t));
                }
                self.body(concat(header), body)
            }
            Node::Error => text("<error>"),
        }
    }

    /// The body of a function, method or macro: a block, or `=> expr;`.
    fn body(&mut self, header: Doc, body: &Expr) -> Doc {
        if is_block(body) {
            concat(vec![header, text(" "), self.expr(body, EXPR, true)])
        } else {
            let body = self.expr(body, EXPR, true);
            concat(vec![header, text(" =>"), group(nest(concat(vec![Doc::Line, body]))), text(";")])
        }
    }

    fn type_header(&mut self, d: &DecType) -> Doc {
        let mut parts = vec![text("type "), text(d.name().clone())];
        if !d.agrs().is_empty() {
            let args = d.agrs().iter().map(|a| self.dec_var(a)).collect();
            parts.push(self.list("(", args, ")"));
        }
        if let DecType::WithInherits {
            inherits_name,
            inherits_args,
            ..
        } = d
        {
            parts.push(text(format!(" inherits {}", inherits_name)));
            if !inherits_args.is_empty() {
                let args = inherits_args.iter().map(|a| self.expr(a, EXPR, true)).collect();
                parts.push(self.list("(", args, ")"));
            }
        }
        concat(parts)
    }

    fn signature(&mut self, d: &DecFunc) -> Doc {
        let args = d.args().iter().map(|a| self.dec_var(a)).collect();
        let mut parts = vec![text(d.name()), self.list("(", args, ")")];
        if let DecFunc::WithType { type_v, .. } = d {
            parts.push(text(": "));
            parts.push(self.imp_type(type_v));
        }
        concat(parts)
    }

    fn dec_var(&mut self, var: &DecVar) -> Doc {
        match var {
            DecVar::WithType { name, type_v, .. } => {
                concat(vec![text(name.clone()), text(": "), self.imp_type(type_v)])
            }
            DecVar::NoType { name, .. } => text(name.clone()),
            DecVar::Error => text("<error>"),
        }
    }

    fn imp_type(&mut self, t: &ImpType) -> Doc {
        match t {
            ImpType::Literal { name, .. } => text(name.clone()),
            ImpType::WithVec { imp_type, .. } => concat(vec![self.imp_type(imp_type), text("[]")]),
            ImpType::WithIter { imp_type, .. } => concat(vec![self.imp_type(imp_type), text("*")]),
            ImpType::WithFunc {
                args, return_type, ..
            } => {
                let args = args.iter().map(|a| self.imp_type(a)).collect();
                concat(vec![
                    self.list("(", args, ")"),
                    text(" -> "),
                    self.imp_type(return_type),
                ])
            }
            ImpType::Error => text("<error>"),
        }
    }

    fn macro_param(&mut self, param: &MacroParam) -> Doc {
        let prefix = match param.kind {
            MacroParamKind::Value => "",
            MacroParamKind::Body => "*",
            MacroParamKind::Symbol => "@",
            MacroParamKind::Placeholder => "$",
        };
        let mut parts = vec![text(format!("{}{}", prefix, param.name))];
        if let Some(t) = &param.type_v {
            parts.push(text(": "));
            parts.push(self.imp_type(t));
        }
        concat(parts)
    }

    /// `(a, b, c)`, broken with one element per line when it does not fit.
    fn list(&mut self, open: &str, items: Vec<Doc>, close: &str) -> Doc {
        if items.is_empty() {
            return text(format!("{}{}", open, close));
        }
        if hugs(&items) {
            return concat(vec![text(open), join(items, text(", ")), text(close)]);
        }
        group(concat(vec![
            text(open),
            nest(concat(vec![Doc::SoftLine, join(items, concat(vec![text(","), Doc::Line]))])),
            Doc::SoftLine,
            text(close),
        ]))
    }

    /// An expression as an operand of the given level. `tail` says that
    /// nothing follows it up to the end of the enclosing expression, where a
    /// let, if, while or for needs no parentheses.
    fn expr(&mut self, expr: &Expr, min: u8, tail: bool) -> Doc {
        let parens = level(expr) < min && !(tail && is_keyword(expr));
        let doc = self.expr_inner(expr, tail || parens);
        if parens {
            concat(vec![text("("), doc, text(")")])
        } else {
            doc
        }
    }

    fn expr_inner(&mut self, expr: &Expr, tail: bool) -> Doc {
        match expr {
            Expr::Number(s, _) | Expr::Variable(s, _) | Expr::String(s, _) => text(s.clone()),
            Expr::Boolean(b, _) => text(b.to_string()),
            Expr::Symbol(name, _) => text(format!("@{}", name)),
            Expr::Vector(items, _) => {
                let items = items.iter().map(|i| self.expr(i, EXPR, true)).collect();
                self.list("[", items, "]")
            }
            Expr::VecExpr {
                expr,
                variable,
                iterable,
                ..
            } => concat(vec![
                text("["),
                // The head of a generator is a boolean expression.
                self.expr(expr, OR, false),
                text(" | "),
                self.dec_var(variable),
                text(" in "),
                self.expr(iterable, EXPR, true),
                text("]"),
            ]),
            Expr::BinaryOp { lhs, op, rhs, .. } => {
                let (left, right) = operand_levels(op);
                let lhs = self.expr(lhs, left, false);
                let rhs = if right == ATOM {
                    self.power_operand(rhs, tail)
                } else {
                    self.expr(rhs, right, tail)
                };
                concat(vec![lhs, text(format!(" {} ", binary_symbol(op))), rhs])
            }
            Expr::UnaryOp { op, expr, .. } => match op {
                // `!(a == b)` reads better than `!a == b`, which is the same.
                UnaryOp::Not => concat(vec![text("!"), self.expr(expr, ADD, tail)]),
                UnaryOp::Negate => concat(vec![text("-"), self.expr(expr, NEGATE, tail)]),
            },
            Expr::FunctionCall { invoke, args, .. } => {
                let invoke = self.expr(invoke, ATOM, false);
                let args = args.iter().map(|a| self.expr(a, EXPR, true)).collect();
                concat(vec![invoke, self.list("(", args, ")")])
            }
            Expr::BlockCall {
                invoke, args, body, ..
            } => {
                let invoke = self.expr(invoke, ATOM, false);
                let args = args.iter().map(|a| self.expr(a, EXPR, true)).collect();
                let args = self.list("(", args, ")");
                concat(vec![invoke, args, text(" "), self.expr(body, ATOM, false)])
            }
            Expr::Assign { expr_set, expr, .. } => concat(vec![
                self.expr(expr_set, ATOM, false),
                text(" := "),
                self.expr(expr, EXPR, tail),
            ]),
            Expr::IfElse { .. } => self.if_else(expr),
            Expr::While {
                condition, expr, ..
            } => {
                let header = concat(vec![text("while ("), self.expr(condition, EXPR, true), text(")")]);
                self.clause(header, expr)
            }
            Expr::For {
                d, iterable, expr, ..
            } => {
                let header = concat(vec![
                    text("for ("),
                    self.dec_var(d),
                    text(" in "),
                    self.expr(iterable, EXPR, true),
                    text(")"),
                ]);
                self.clause(header, expr)
            }
            Expr::Block { exprs, span } => {
                let items = exprs.iter().map(Item::Instruction).collect();
                self.braces(items, span)
            }
            Expr::Let {
                variables, expr, ..
            } => {
                let variables: Vec<Doc> = variables
                    .iter()
                    .map(|(var, value)| {
                        concat(vec![self.dec_var(var), text(" = "), self.expr(value, EXPR, true)])
                    })
                    .collect();
                let variables = if hugs(&variables) {
                    join(variables, text(", "))
                } else {
                    group(nest(join(variables, concat(vec![text(","), Doc::Line]))))
                };
                let header = concat(vec![text("let "), variables, text(" in")]);
                self.clause(header, expr)
            }
            Expr::Property { expr, name, .. } => {
                concat(vec![self.expr(expr, ATOM, false), text("."), text(name.clone())])
            }
            Expr::NewType { name, args, .. } => {
                let args = args.iter().map(|a| self.expr(a, EXPR, true)).collect();
                concat(vec![text(format!("new {}", name)), self.list("(", args, ")")])
            }
            Expr::Index { expr_arr, expr, .. } => concat(vec![
                self.expr(expr_arr, ATOM, false),
                text("["),
                self.expr(expr, EXPR, true),
                text("]"),
            ]),
            Expr::As { expr, imp_type, .. } => {
                concat(vec![self.expr(expr, ATOM, false), text(" as "), self.imp_type(imp_type)])
            }
            Expr::Is { expr, imp_type, .. } => {
                concat(vec![self.expr(expr, ATOM, false), text(" is "), self.imp_type(imp_type)])
            }
            Expr::Lambda {
                args,
                return_type,
                expr,
                ..
            } => {
                let header = match (args.as_slice(), return_type) {
                    ([DecVar::NoType { name, .. }], None) => text(name.clone()),
                    _ => {
                        let args = args.iter().map(|a| self.dec_var(a)).collect();
                        let mut parts = vec![self.list("(", args, ")")];
                        if let Some(t) = return_type {
                            parts.push(text(": "));
                            parts.push(self.imp_type(t));
                        }
                        concat(parts)
                    }
                };
                let header = concat(vec![header, text(" =>")]);
                self.clause(header, expr)
            }
            Expr::Match { expr, cases, span } => {
                let subject = self.expr(expr, EXPR, true);
                let items = cases.iter().map(Item::Case).collect();
                concat(vec![text("match ("), subject, text(") "), self.braces(items, span)])
            }
            Expr::Error => text("<error>"),
        }
    }

    /// The right operand of ^ and %: an atom, or a negated one.
    fn power_operand(&mut self, expr: &Expr, tail: bool) -> Doc {
        match expr {
            Expr::UnaryOp {
                op: UnaryOp::Negate,
                expr,
                ..
            } => concat(vec![text("-"), self.power_operand(expr, tail)]),
            _ => self.expr(expr, ATOM, tail),
        }
    }

    /// A header followed by a body: a block on the same line, or an
    /// expression that goes to the next line when it does not fit in the
    /// rest of the line, or when it has a block.
    fn clause(&mut self, header: Doc, body: &Expr) -> Doc {
        if is_block(body) {
            concat(vec![header, text(" "), self.expr(body, EXPR, true)])
        } else {
            let body = self.expr(body, EXPR, true);
            concat(vec![header, group(nest(concat(vec![Doc::Line, body])))])
        }
    }

    /// `if (c) a elif (d) b else e`. A branch that is a block keeps `}` and
    /// the next keyword on one line; the other branches go on lines of their
    /// own when the whole does not fit.
    fn if_else(&mut self, expr: &Expr) -> Doc {
        let mut parts = Vec::new();
        let mut keyword = "if";
        let mut current = expr;

        loop {
            let Expr::IfElse {
                condition,
                then_branch,
                else_branch,
                ..
            } = current
            else {
                break;
            };
            parts.push(text(format!("{} (", keyword)));
            // The condition is a boolean expression.
            parts.push(self.expr(condition, OR, false));
            parts.push(text(")"));
            parts.push(self.branch(then_branch));
            parts.push(if is_block(then_branch) { text(" ") } else { Doc::Line });

            if matches!(**else_branch, Expr::IfElse { .. }) {
                keyword = "elif";
                current = else_branch;
            } else {
                parts.push(text("else"));
                parts.push(self.branch(else_branch));
                break;
            }
        }
        group(concat(parts))
    }

    fn branch(&mut self, branch: &Expr) -> Doc {
        if is_block(branch) {
            concat(vec![text(" "), self.expr(branch, EXPR, true)])
        } else {
            let branch = self.expr(branch, EXPR, true);
            group(nest(concat(vec![Doc::Line, branch])))
        }
    }

    fn case(&mut self, case: &MatchCase) -> Doc {
        let head = match &case.pattern {
            Some(pattern) => concat(vec![text("case ("), self.pattern(pattern, EXPR), text(") =>")]),
            None => text("default =>"),
        };
        concat(vec![self.clause(head, &case.body), text(";")])
    }

    fn pattern(&mut self, pattern: &Pattern, min: u8) -> Doc {
        let (level, doc) = match pattern {
            Pattern::Var { name, type_v, .. } => {
                let mut parts = vec![text(name.clone())];
                if let Some(t) = type_v {
                    parts.push(text(": "));
                    parts.push(self.imp_type(t));
                }
                (ATOM, concat(parts))
            }
            Pattern::Literal(expr) => (ATOM, self.expr(expr, ATOM, false)),
            Pattern::Binary { lhs, op, rhs, .. } => {
                let level = binary_level(op);
                let (left, right) = operand_levels(op);
                let doc = concat(vec![
                    self.pattern(lhs, left),
                    text(format!(" {} ", binary_symbol(op))),
                    self.pattern(rhs, right),
                ]);
                (level, doc)
            }
            Pattern::Unary { op, inner, .. } => {
                let symbol = if *op == UnaryOp::Not { "!" } else { "-" };
                (NEGATE, concat(vec![text(symbol), self.pattern(inner, NEGATE)]))
            }
        };
        if level < min {
            concat(vec![text("("), doc, text(")")])
        } else {
            doc
        }
    }
}

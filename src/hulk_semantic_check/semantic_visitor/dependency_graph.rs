use crate::hulk_ast::{BinaryOp, DecType, DecVar, Expr, ImpType, Node, Span, UnaryOp};
use crate::hulk_visitor::ExprVisitor;
use std::collections::{HashMap, HashSet};

/// Groups the nodes of the program (functions, types and the main expression)
/// in strongly connected components of their dependency graph, ordered so
/// that every component comes after the components it depends on.
///
/// An edge u -> v means that inferring u needs the signatures of v. Arguments
/// are inferred only from the body of their function, so callees never depend
/// on their callers.
pub fn dependency_order(graph: &Vec<HashSet<usize>>) -> Vec<Vec<usize>> {
    Tarjan::new(graph).sccs()
}

/// The nodes that depend, directly or transitively, on any of `nodes`,
/// including them.
pub fn dependents_of(graph: &Vec<HashSet<usize>>, nodes: &HashSet<usize>) -> HashSet<usize> {
    let mut reached = nodes.clone();
    let mut pending: Vec<usize> = nodes.iter().cloned().collect();

    while let Some(v) = pending.pop() {
        for (u, edges) in graph.iter().enumerate() {
            if edges.contains(&v) && reached.insert(u) {
                pending.push(u);
            }
        }
    }

    reached
}

enum Reference {
    Name(String),
    New(String),
    Member(String),
}

/// The dependency graph of the program: the edges of node i are the nodes it
/// depends on.
pub fn build_graph(program: &Vec<Node>) -> Vec<HashSet<usize>> {
    let mut functions: HashMap<String, usize> = HashMap::new();
    let mut types: HashMap<String, usize> = HashMap::new();
    let mut members: HashMap<String, Vec<usize>> = HashMap::new();

    for (i, node) in program.iter().enumerate() {
        match node {
            Node::Function { d, .. } => {
                functions.insert(d.name(), i);
            }
            Node::Type {
                d,
                properties,
                functions: methods,
                ..
            } => {
                types.insert(d.name().clone(), i);

                let method_names = methods.iter().filter_map(|m| match m {
                    Node::Function { d, .. } => Some(d.name()),
                    _ => None,
                });
                let property_names = properties.iter().map(|(p, _)| p.name());

                for name in method_names.chain(property_names) {
                    members.entry(name).or_default().push(i);
                }
            }
            _ => {}
        }
    }

    let mut graph: Vec<HashSet<usize>> = vec![HashSet::new(); program.len()];

    for (u, node) in program.iter().enumerate() {
        let mut collector = ReferenceCollector { references: vec![] };

        match node {
            Node::Expression(expr) => collector.visit_expr(expr),
            Node::Function { body, .. } => collector.visit_expr(body),
            Node::Type {
                d,
                properties,
                functions: methods,
                ..
            } => {
                if let DecType::WithInherits {
                    inherits_name,
                    inherits_args,
                    ..
                } = d
                {
                    collector.references.push(Reference::New(inherits_name.clone()));
                    inherits_args.iter().for_each(|arg| collector.visit_expr(arg));
                }

                properties.iter().for_each(|(_, expr)| collector.visit_expr(expr));

                for method in methods {
                    if let Node::Function { body, .. } = method {
                        collector.visit_expr(body);
                    }
                }
            }
            _ => {}
        }

        for reference in collector.references {
            match reference {
                Reference::Name(name) => {
                    if let Some(&v) = functions.get(&name) {
                        graph[u].insert(v);
                    }
                }
                Reference::New(name) => {
                    if let Some(&v) = types.get(&name) {
                        graph[u].insert(v);
                    }
                }
                Reference::Member(name) => {
                    for &v in members.get(&name).into_iter().flatten() {
                        graph[u].insert(v);
                    }
                }
            }
        }
    }

    graph
}

struct ReferenceCollector {
    references: Vec<Reference>,
}

impl ExprVisitor<()> for ReferenceCollector {
    fn visit_number(&mut self, _: &String) {}

    fn visit_variable(&mut self, name: &String, _: &Span) {
        self.references.push(Reference::Name(name.clone()));
    }

    fn visit_string(&mut self, _: &String) {}

    fn visit_boolean(&mut self, _: &bool) {}

    fn visit_vector(&mut self, elements: &Vec<Expr>, _: &Span) {
        elements.iter().for_each(|e| self.visit_expr(e));
    }

    fn visit_binary(&mut self, lhs: &Expr, rhs: &Expr, _: &BinaryOp, _: &Span) {
        self.visit_expr(lhs);
        self.visit_expr(rhs);
    }

    fn visit_unary(&mut self, inner: &Expr, _: &UnaryOp, _: &Span) {
        self.visit_expr(inner);
    }

    fn visit_function_call(&mut self, invoke: &Expr, args: &Vec<Expr>, _: &Span) {
        self.visit_expr(invoke);
        args.iter().for_each(|a| self.visit_expr(a));
    }

    fn visit_vec_expr(&mut self, _: &DecVar, body: &Expr, iterable: &Expr, _: &Span) {
        self.visit_expr(body);
        self.visit_expr(iterable);
    }

    fn visit_assign(&mut self, expr_set: &Expr, expr: &Expr, _: &Span) {
        self.visit_expr(expr_set);
        self.visit_expr(expr);
    }

    fn visit_if_else(&mut self, cond: &Expr, then: &Expr, els: &Expr, _: &Span) {
        self.visit_expr(cond);
        self.visit_expr(then);
        self.visit_expr(els);
    }

    fn visit_for(&mut self, _: &DecVar, iterable: &Expr, body: &Expr, _: &Span) {
        self.visit_expr(iterable);
        self.visit_expr(body);
    }

    fn visit_while(&mut self, cond: &Expr, body: &Expr, _: &Span) {
        self.visit_expr(cond);
        self.visit_expr(body);
    }

    fn visit_block(&mut self, exprs: &Vec<Expr>, _: &Span) {
        exprs.iter().for_each(|e| self.visit_expr(e));
    }

    fn visit_let(&mut self, vars: &Vec<(DecVar, Expr)>, body: &Expr, _: &Span) {
        vars.iter().for_each(|(_, e)| self.visit_expr(e));
        self.visit_expr(body);
    }

    fn visit_property(&mut self, name: &String, inner: &Expr, _: &Span) {
        self.references.push(Reference::Member(name.clone()));
        self.visit_expr(inner);
    }

    fn visit_new_type(&mut self, name: &String, args: &Vec<Expr>, _: &Span) {
        self.references.push(Reference::New(name.clone()));
        args.iter().for_each(|a| self.visit_expr(a));
    }

    fn visit_index(&mut self, arr: &Expr, idx: &Expr, _: &Span) {
        self.visit_expr(arr);
        self.visit_expr(idx);
    }

    fn visit_as(&mut self, inner: &Expr, _: &ImpType, _: &Span) {
        self.visit_expr(inner);
    }

    fn visit_is(&mut self, inner: &Expr, _: &ImpType, _: &Span) {
        self.visit_expr(inner);
    }

    fn visit_lambda(&mut self, _: &Vec<DecVar>, _: &Option<ImpType>, inner: &Expr) {
        self.visit_expr(inner);
    }

    fn visit_error(&mut self) {}
}

/// Tarjan's algorithm. Components are produced after every component they
/// reach, so dependencies come first.
struct Tarjan<'a> {
    graph: &'a Vec<HashSet<usize>>,
    index: Vec<Option<usize>>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    stack: Vec<usize>,
    next_index: usize,
    sccs: Vec<Vec<usize>>,
}

impl<'a> Tarjan<'a> {
    fn new(graph: &'a Vec<HashSet<usize>>) -> Self {
        let n = graph.len();

        Self {
            graph,
            index: vec![None; n],
            low: vec![0; n],
            on_stack: vec![false; n],
            stack: vec![],
            next_index: 0,
            sccs: vec![],
        }
    }

    fn sccs(mut self) -> Vec<Vec<usize>> {
        for v in 0..self.graph.len() {
            if self.index[v].is_none() {
                self.connect(v);
            }
        }

        self.sccs
    }

    fn connect(&mut self, v: usize) {
        self.index[v] = Some(self.next_index);
        self.low[v] = self.next_index;
        self.next_index += 1;
        self.stack.push(v);
        self.on_stack[v] = true;

        let mut neighbours: Vec<usize> = self.graph[v].iter().cloned().collect();
        neighbours.sort();

        for w in neighbours {
            match self.index[w] {
                None => {
                    self.connect(w);
                    self.low[v] = self.low[v].min(self.low[w]);
                }
                Some(index_w) if self.on_stack[w] => {
                    self.low[v] = self.low[v].min(index_w);
                }
                _ => {}
            }
        }

        if Some(self.low[v]) == self.index[v] {
            let mut scc = vec![];

            loop {
                let w = self.stack.pop().unwrap();
                self.on_stack[w] = false;
                scc.push(w);

                if w == v {
                    break;
                }
            }

            // Keep the program order inside a component.
            scc.sort();
            self.sccs.push(scc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hulk_parser::parse_input;

    fn graph_of(edges: &[(usize, usize)], n: usize) -> Vec<HashSet<usize>> {
        let mut graph = vec![HashSet::new(); n];

        for &(u, v) in edges {
            graph[u].insert(v);
        }

        graph
    }

    #[test]
    fn tarjan_orders_dependencies_first() {
        // 0 -> 1 -> 2, 2 -> 1 (cycle {1, 2}), 3 alone
        let graph = graph_of(&[(0, 1), (1, 2), (2, 1)], 4);

        assert_eq!(Tarjan::new(&graph).sccs(), vec![vec![1, 2], vec![0], vec![3]]);
    }

    #[test]
    fn callees_come_before_callers() {
        let program = parse_input("function f() => g(1); function g(x) => x; f();").unwrap();

        // g, then f, then main: g does not depend on its callers.
        assert_eq!(dependency_order(&build_graph(&program)), vec![vec![1], vec![0], vec![2]]);
    }

    #[test]
    fn recursion_is_one_component() {
        let program = parse_input(
            "function even(n) => if (n == 0) true else odd(n - 1);
             function odd(n) => if (n == 0) false else even(n - 1);
             even(2);",
        )
        .unwrap();

        assert_eq!(dependency_order(&build_graph(&program)), vec![vec![0, 1], vec![2]]);
    }

    #[test]
    fn dependents_are_transitive() {
        // 0 -> 1 -> 2, 3 alone
        let graph = graph_of(&[(0, 1), (1, 2)], 4);

        assert_eq!(dependents_of(&graph, &HashSet::from([2])), HashSet::from([0, 1, 2]));
        assert_eq!(dependents_of(&graph, &HashSet::from([3])), HashSet::from([3]));
    }
}

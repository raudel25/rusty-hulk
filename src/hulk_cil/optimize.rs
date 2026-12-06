//! Optimizations of the CIL, function by function:
//!
//! - copy propagation and constant folding inside each basic block;
//! - folding of branches whose condition is a constant;
//! - removal of unreachable code, by reachability in the control flow graph;
//! - removal of dead code, by liveness analysis (a backward data flow);
//! - removal of labels nobody jumps to and of unused locals.
//!
//! They never change what a program does, including its runtime errors: an
//! instruction is only removed when it cannot fail, and operations are only
//! folded when their operands are constants of the right type.

use crate::hulk_backend::math;
use crate::hulk_cil::ir::{BinaryOp, Function, Instr, InstrKind, Program, UnaryOp};
use std::collections::{HashMap, HashSet};

/// The most rounds of the passes over a function; they usually settle in two
/// or three.
const MAX_ROUNDS: usize = 10;

pub fn optimize(program: &mut Program) {
    for function in &mut program.functions {
        optimize_function(function);
    }
}

fn optimize_function(f: &mut Function) {
    for _ in 0..MAX_ROUNDS {
        let before = f.body.len();
        let mut changed = propagate(f);
        changed |= remove_unreachable(f);
        changed |= remove_dead(f);
        changed |= remove_jumps_to_next(f);
        changed |= remove_unused_labels(f);
        if !changed && f.body.len() == before {
            break;
        }
    }
    remove_unused_locals(f);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Constant {
    Number(f64),
    Boolean(bool),
}

/// The locals an instruction reads and the one it writes.
fn uses_and_def(kind: &InstrKind) -> (Vec<&String>, Option<&String>) {
    match kind {
        InstrKind::Assign { dst, src } => (vec![src], Some(dst)),
        InstrKind::Number { dst, .. }
        | InstrKind::Boolean { dst, .. }
        | InstrKind::Null { dst }
        | InstrKind::Load { dst, .. }
        | InstrKind::Allocate { dst, .. } => (vec![], Some(dst)),
        InstrKind::Binary { dst, lhs, rhs, .. } | InstrKind::Same { dst, lhs, rhs } => {
            (vec![lhs, rhs], Some(dst))
        }
        InstrKind::Unary { dst, src, .. } => (vec![src], Some(dst)),
        InstrKind::Label(_) | InstrKind::Goto(_) => (vec![], None),
        InstrKind::IfGoto { cond, .. } => (vec![cond], None),
        InstrKind::Return(value) | InstrKind::Param(value) | InstrKind::Print(value) => {
            (vec![value], None)
        }
        InstrKind::Call { dst, .. } | InstrKind::VCall { dst, .. } => (vec![], Some(dst)),
        InstrKind::GetAttr { dst, object, .. } => (vec![object], Some(dst)),
        InstrKind::SetAttr { object, value, .. } => (vec![object, value], None),
        InstrKind::Array { dst, size, .. } => (vec![size], Some(dst)),
        InstrKind::GetIndex { dst, vector, index } => (vec![vector, index], Some(dst)),
        InstrKind::SetIndex { vector, index, value } => (vec![vector, index, value], None),
        InstrKind::Length { dst, vector } => (vec![vector], Some(dst)),
        InstrKind::IsType { dst, value, .. } | InstrKind::Cast { dst, value, .. } => {
            (vec![value], Some(dst))
        }
    }
}

/// Replaces the locals an instruction reads.
fn rename_uses(kind: &mut InstrKind, rename: impl Fn(&String) -> Option<String>) {
    let apply = |name: &mut String| {
        if let Some(new) = rename(name) {
            *name = new;
        }
    };
    match kind {
        InstrKind::Assign { src, .. } | InstrKind::Unary { src, .. } => apply(src),
        InstrKind::Binary { lhs, rhs, .. } | InstrKind::Same { lhs, rhs, .. } => {
            apply(lhs);
            apply(rhs);
        }
        InstrKind::IfGoto { cond, .. } => apply(cond),
        InstrKind::Return(value) | InstrKind::Param(value) | InstrKind::Print(value) => apply(value),
        InstrKind::GetAttr { object, .. } => apply(object),
        InstrKind::SetAttr { object, value, .. } => {
            apply(object);
            apply(value);
        }
        InstrKind::Array { size, .. } => apply(size),
        InstrKind::GetIndex { vector, index, .. } => {
            apply(vector);
            apply(index);
        }
        InstrKind::SetIndex { vector, index, value } => {
            apply(vector);
            apply(index);
            apply(value);
        }
        InstrKind::Length { vector, .. } => apply(vector),
        InstrKind::IsType { value, .. } | InstrKind::Cast { value, .. } => apply(value),
        InstrKind::Number { .. }
        | InstrKind::Boolean { .. }
        | InstrKind::Null { .. }
        | InstrKind::Load { .. }
        | InstrKind::Allocate { .. }
        | InstrKind::Label(_)
        | InstrKind::Goto(_)
        | InstrKind::Call { .. }
        | InstrKind::VCall { .. } => {}
    }
}

/// Whether removing the instruction, when its result is not used, keeps the
/// behavior: it cannot fail and has no effects.
fn is_pure(kind: &InstrKind) -> bool {
    matches!(
        kind,
        InstrKind::Assign { .. }
            | InstrKind::Number { .. }
            | InstrKind::Boolean { .. }
            | InstrKind::Null { .. }
            | InstrKind::Load { .. }
            | InstrKind::Same { .. }
            | InstrKind::IsType { .. }
    )
}

fn ends_block(kind: &InstrKind) -> bool {
    matches!(
        kind,
        InstrKind::Label(_) | InstrKind::Goto(_) | InstrKind::IfGoto { .. } | InstrKind::Return(_)
    )
}

fn fold_binary(op: BinaryOp, a: Constant, b: Constant) -> Option<Constant> {
    let (Constant::Number(x), Constant::Number(y)) = (a, b) else {
        return None;
    };
    Some(match op {
        BinaryOp::Add => Constant::Number(x + y),
        BinaryOp::Subtract => Constant::Number(x - y),
        BinaryOp::Multiply => Constant::Number(x * y),
        BinaryOp::Divide => Constant::Number(x / y),
        BinaryOp::Power => Constant::Number(math::pow(x, y)),
        BinaryOp::Modulus => Constant::Number(math::modulus(x, y)),
        BinaryOp::Less => Constant::Boolean(x < y),
        BinaryOp::LessEqual => Constant::Boolean(x <= y),
        BinaryOp::Greater => Constant::Boolean(x > y),
        BinaryOp::GreaterEqual => Constant::Boolean(x >= y),
        BinaryOp::Equal => Constant::Boolean(x == y),
        BinaryOp::NotEqual => Constant::Boolean(x != y),
    })
}

fn fold_unary(op: UnaryOp, a: Constant) -> Option<Constant> {
    match (op, a) {
        (UnaryOp::Negate, Constant::Number(x)) => Some(Constant::Number(-x)),
        (UnaryOp::Not, Constant::Boolean(b)) => Some(Constant::Boolean(!b)),
        _ => None,
    }
}

fn constant_instr(dst: String, value: Constant) -> InstrKind {
    match value {
        Constant::Number(value) => InstrKind::Number { dst, value },
        Constant::Boolean(value) => InstrKind::Boolean { dst, value },
    }
}

/// Copy propagation, constant folding and branch folding, block by block.
/// After `t = x`, later reads of `t` read `x`, until either is written.
fn propagate(f: &mut Function) -> bool {
    let mut changed = false;
    let mut copies: HashMap<String, String> = HashMap::new();
    let mut constants: HashMap<String, Constant> = HashMap::new();

    for instr in &mut f.body {
        if matches!(instr.kind, InstrKind::Label(_)) {
            copies.clear();
            constants.clear();
            continue;
        }

        // Read the originals of the copies.
        let before = format!("{}", instr.kind);
        rename_uses(&mut instr.kind, |name| copies.get(name).cloned());
        changed |= format!("{}", instr.kind) != before;

        // Fold operations on constants and branches on constants.
        let folded = match &instr.kind {
            InstrKind::Binary { dst, op, lhs, rhs } => match (constants.get(lhs), constants.get(rhs)) {
                (Some(a), Some(b)) => fold_binary(*op, *a, *b).map(|c| constant_instr(dst.clone(), c)),
                _ => None,
            },
            InstrKind::Unary { dst, op, src } => constants
                .get(src)
                .and_then(|a| fold_unary(*op, *a))
                .map(|c| constant_instr(dst.clone(), c)),
            // `x = x` does nothing.
            InstrKind::Assign { dst, src } if dst == src => Some(InstrKind::Label(String::new())),
            InstrKind::Assign { dst, src } => constants
                .get(src)
                .map(|c| constant_instr(dst.clone(), *c)),
            InstrKind::IfGoto { cond, label } => match constants.get(cond) {
                Some(Constant::Boolean(true)) => Some(InstrKind::Goto(label.clone())),
                // Never taken: an empty label, removed below.
                Some(Constant::Boolean(false)) => Some(InstrKind::Label(String::new())),
                _ => None,
            },
            _ => None,
        };
        if let Some(kind) = folded {
            instr.kind = kind;
            changed = true;
        }

        // What the instruction writes is no longer a known copy or constant.
        let (_, def) = uses_and_def(&instr.kind);
        if let Some(dst) = def.cloned() {
            copies.retain(|copy, source| *copy != dst && *source != dst);
            constants.remove(&dst);
            match &instr.kind {
                InstrKind::Assign { src, .. } if *src != dst => {
                    copies.insert(dst, src.clone());
                }
                InstrKind::Number { value, .. } => {
                    constants.insert(dst, Constant::Number(*value));
                }
                InstrKind::Boolean { value, .. } => {
                    constants.insert(dst, Constant::Boolean(*value));
                }
                _ => {}
            }
        }

        if ends_block(&instr.kind) {
            copies.clear();
            constants.clear();
        }
    }

    // The empty labels left by branches that are never taken and by
    // assignments that do nothing.
    let before = f.body.len();
    f.body
        .retain(|instr| !matches!(&instr.kind, InstrKind::Label(label) if label.is_empty()));
    changed || f.body.len() != before
}

/// The instructions that can run after each one.
fn successors(f: &Function) -> Vec<Vec<usize>> {
    let labels: HashMap<&str, usize> = f
        .body
        .iter()
        .enumerate()
        .filter_map(|(i, instr)| match &instr.kind {
            InstrKind::Label(label) => Some((label.as_str(), i)),
            _ => None,
        })
        .collect();
    let next = |i: usize| if i + 1 < f.body.len() { vec![i + 1] } else { vec![] };

    f.body
        .iter()
        .enumerate()
        .map(|(i, instr)| match &instr.kind {
            InstrKind::Goto(label) => vec![labels[label.as_str()]],
            InstrKind::IfGoto { label, .. } => {
                let mut all = next(i);
                all.push(labels[label.as_str()]);
                all
            }
            InstrKind::Return(_) => vec![],
            _ => next(i),
        })
        .collect()
}

fn remove_unreachable(f: &mut Function) -> bool {
    if f.body.is_empty() {
        return false;
    }
    let successors = successors(f);
    let mut reachable = vec![false; f.body.len()];
    let mut pending = vec![0];
    while let Some(i) = pending.pop() {
        if !reachable[i] {
            reachable[i] = true;
            pending.extend(&successors[i]);
        }
    }

    let before = f.body.len();
    let mut i = 0;
    f.body.retain(|_| {
        i += 1;
        reachable[i - 1]
    });
    f.body.len() != before
}

/// Liveness: a local is live after an instruction if some path from there
/// reads it before writing it. Pure instructions whose result is dead go.
fn remove_dead(f: &mut Function) -> bool {
    let mut changed = false;

    loop {
        let successors = successors(f);
        let n = f.body.len();
        let mut live_in: Vec<HashSet<String>> = vec![HashSet::new(); n];

        let mut stable = false;
        while !stable {
            stable = true;
            for i in (0..n).rev() {
                let mut live: HashSet<String> = successors[i]
                    .iter()
                    .flat_map(|s| live_in[*s].iter().cloned())
                    .collect();
                let (uses, def) = uses_and_def(&f.body[i].kind);
                if let Some(dst) = def {
                    live.remove(dst);
                }
                live.extend(uses.into_iter().cloned());
                if live != live_in[i] {
                    live_in[i] = live;
                    stable = false;
                }
            }
        }

        let dead: Vec<bool> = (0..n)
            .map(|i| {
                let (_, def) = uses_and_def(&f.body[i].kind);
                let live_out = successors[i].iter().any(|s| def.is_some_and(|d| live_in[*s].contains(d)));
                is_pure(&f.body[i].kind) && !live_out
            })
            .collect();
        if !dead.contains(&true) {
            return changed;
        }

        let mut i = 0;
        f.body.retain(|_: &Instr| {
            i += 1;
            !dead[i - 1]
        });
        changed = true;
    }
}

/// `GOTO L` right before `LABEL L`.
fn remove_jumps_to_next(f: &mut Function) -> bool {
    let before = f.body.len();
    let jumps: Vec<bool> = (0..f.body.len())
        .map(|i| match (&f.body[i].kind, f.body.get(i + 1).map(|next| &next.kind)) {
            (InstrKind::Goto(target), Some(InstrKind::Label(label))) => target == label,
            _ => false,
        })
        .collect();
    let mut i = 0;
    f.body.retain(|_| {
        i += 1;
        !jumps[i - 1]
    });
    f.body.len() != before
}

fn remove_unused_labels(f: &mut Function) -> bool {
    let targets: HashSet<String> = f
        .body
        .iter()
        .filter_map(|instr| match &instr.kind {
            InstrKind::Goto(label) | InstrKind::IfGoto { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect();
    let before = f.body.len();
    f.body
        .retain(|instr| !matches!(&instr.kind, InstrKind::Label(label) if !targets.contains(label)));
    f.body.len() != before
}

fn remove_unused_locals(f: &mut Function) {
    let used: HashSet<String> = f
        .body
        .iter()
        .flat_map(|instr| {
            let (uses, def) = uses_and_def(&instr.kind);
            uses.into_iter().chain(def).cloned().collect::<Vec<_>>()
        })
        .collect();
    f.locals.retain(|local| used.contains(local));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hulk_cil::lower;
    use crate::{hulk_parser, hulk_semantic_check};

    fn optimized(code: &str, name: &str) -> String {
        let program = hulk_parser::parse_input(code).expect("parser errors");
        let checked = hulk_semantic_check::check(&program).expect("semantic errors");
        let mut cil = lower(&checked);
        optimize(&mut cil);
        cil.functions
            .iter()
            .find(|f| f.name == name)
            .unwrap()
            .to_string()
    }

    #[test]
    fn copies_are_propagated_and_dead_code_removed() {
        let code = "function sign(x: Number): Number => if (x < 0) -1 else 1; sign(2);";

        assert_eq!(
            optimized(code, "sign"),
            "\
function sign {
    PARAM x_0 ;
    LOCAL t1 ;
    LOCAL t2 ;
    LOCAL t3 ;
    t1 = 0 ;
    t2 = x_0 < t1 ;
    IF t2 GOTO L0 ;
    t3 = 1 ;
    GOTO L1 ;
  LABEL L0 ;
    t3 = -1 ;
  LABEL L1 ;
    RETURN t3 ;
}
"
        );
    }

    #[test]
    fn constants_are_folded() {
        let code = "function f(): Number => 2 ^ 10 + 3 * -2; f();";

        assert!(optimized(code, "f").contains("= 1018 ;"));
    }

    #[test]
    fn branches_on_constants_are_folded() {
        let code = "function f(): Number => if (1 < 2) 10 else 20; f();";
        let f = optimized(code, "f");

        assert!(!f.contains("IF"), "{}", f);
        assert!(!f.contains("20"), "{}", f);
    }

    #[test]
    fn operations_that_can_fail_are_kept() {
        // n is null at run time: the sum must still fail.
        let code = "function f(): Number => let i = 0, n = while (i > 0) i in { n + 1; 5; }; f();";

        assert!(optimized(code, "f").contains("+"));
    }
}

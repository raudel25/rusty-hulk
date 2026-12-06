//! CIL to x86-64 assembly, in Intel syntax, for macOS (Mach-O, which Apple
//! Silicon runs through Rosetta) and Linux (ELF).
//!
//! The same conventions as `arm64.rs`: locals at fixed offsets below `rbp`,
//! zeroed in the prologue; every argument of a HULK call pushed in 16 bytes,
//! so `rsp` stays 16-aligned at every call, as the System V ABI requires;
//! argument `i` of `n` at `rbp + 16 + 16 * (n - 1 - i)`; the result in `rax`.
//!
//! Only `rax`, `rcx`, `rdx`, `rsi`, `rdi`, `r8`-`r11` and `xmm0`-`xmm1` are
//! used, all of them saved by the caller in the ABI, so C can call a HULK
//! function (`rt_call1`).

use crate::hulk_cil::ir::{BinaryOp, Function, InstrKind, Program, UnaryOp, ENTRY};
use crate::hulk_mips::codegen::mangle;
use crate::hulk_native::tables::{
    type_label, Tables, BOOLEAN_TAG, CANONICAL_NAN, NATIVES, NULL_WORD, POINTER_TAG,
};
use std::collections::HashMap;
use std::fmt::Write;

/// A slot of the frame: `[rbp - 8]` or `[rbp + 16]`.
fn frame(offset: i64) -> String {
    if offset < 0 {
        format!("[rbp - {}]", -offset)
    } else {
        format!("[rbp + {}]", offset)
    }
}

/// The registers of the first arguments in the System V ABI.
const ARGUMENTS: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];

pub fn generate(program: &Program, heap_size: usize, gc_stress: bool, macos: bool) -> String {
    let tables = Tables::new(program);
    // Symbols get an underscore in Mach-O.
    let p = if macos { "_" } else { "" };
    let mut g = Generator {
        tables: &tables,
        p,
        t: String::new(),
        labels: 0,
    };

    writeln!(g.t, "        .intel_syntax noprefix").unwrap();
    writeln!(g.t, "        .text").unwrap();
    g.runtime_glue();
    for f in &program.functions {
        g.function(f);
    }

    let mut code = format!("{}\n{}", g.t, tables.data(program, p, heap_size, gc_stress));
    if !macos {
        // The stack is not executable.
        code.push_str("        .section .note.GNU-stack,\"\",@progbits\n");
    }
    code
}

struct Generator<'t> {
    tables: &'t Tables,
    p: &'static str,
    t: String,
    labels: usize,
}

struct Frame<'f> {
    name: String,
    slots: HashMap<&'f str, i64>,
    pending: usize,
}

impl Frame<'_> {
    fn slot(&self, local: &str) -> i64 {
        self.slots[local]
    }
}

impl<'t> Generator<'t> {
    fn emit(&mut self, line: &str) {
        writeln!(self.t, "        {}", line).unwrap();
    }

    fn label(&mut self) -> String {
        self.labels += 1;
        format!("{}Lhulk{}", self.p, self.labels)
    }

    fn place(&mut self, label: &str) {
        writeln!(self.t, "{}:", label).unwrap();
    }

    fn load(&mut self, reg: &str, offset: i64) {
        self.emit(&format!("mov {}, qword ptr {}", reg, frame(offset)));
    }

    fn store(&mut self, reg: &str, offset: i64) {
        self.emit(&format!("mov qword ptr {}, {}", frame(offset), reg));
    }

    fn constant(&mut self, reg: &str, value: u64) {
        self.emit(&format!("movabs {}, {}", reg, value));
    }

    fn address(&mut self, reg: &str, symbol: &str) {
        self.emit(&format!("lea {}, [rip + {}]", reg, symbol));
    }

    fn global(&self, name: &str) -> String {
        format!("{}{}", self.p, name)
    }

    fn call(&mut self, function: &str) {
        let symbol = self.global(function);
        self.emit(&format!("call {}", symbol));
    }

    /// Fails unless `rax` is a Number: its tag is not 0xFFF9 to 0xFFFB.
    fn check_number(&mut self) {
        let ok = self.label();
        self.emit("mov rcx, rax");
        self.emit("shr rcx, 48");
        self.emit("sub rcx, 0xFFF9");
        self.emit("cmp rcx, 2");
        self.emit(&format!("ja {}", ok));
        self.emit("mov rdi, rax");
        self.call("rt_not_number");
        self.place(&ok);
    }

    fn check_boolean(&mut self) {
        let ok = self.label();
        self.emit("mov rcx, rax");
        self.emit("shr rcx, 48");
        self.emit("cmp rcx, 0xFFF9");
        self.emit(&format!("je {}", ok));
        self.emit("mov rdi, rax");
        self.call("rt_not_boolean");
        self.place(&ok);
    }

    /// Turns the 0 or 1 in `rax` into a Boolean.
    fn tag_boolean(&mut self) {
        self.constant("rcx", BOOLEAN_TAG);
        self.emit("or rax, rcx");
    }

    /// Records the span of the next instruction that can fail.
    fn span(&mut self, start: usize, end: usize) {
        let span = self.global("rt_span");
        self.emit(&format!("mov qword ptr [rip + {}], {}", span, start));
        self.emit(&format!("mov qword ptr [rip + {} + 8], {}", span, end));
    }

    /// Collects if the runtime asked for it.
    fn safepoint(&mut self) {
        let go = self.label();
        let pending = self.global("rt_gc_pending");
        self.emit(&format!("cmp qword ptr [rip + {}], 0", pending));
        self.emit(&format!("je {}", go));
        self.call("rt_safepoint");
        self.place(&go);
    }

    // The trampoline C uses to call a HULK function, and the thunks of the
    // natives.
    fn runtime_glue(&mut self) {
        let call1 = self.global("rt_call1");
        writeln!(self.t, "        .globl {}", call1).unwrap();
        self.place(&call1);
        self.emit("push rbp");
        self.emit("mov rbp, rsp");
        self.emit("sub rsp, 16");
        self.emit("mov qword ptr [rsp], rsi");
        self.emit("mov qword ptr [rsp + 8], 0");
        self.emit("call rdi");
        self.emit("mov rsp, rbp");
        self.emit("pop rbp");
        self.emit("ret");

        for (label, function, arity) in NATIVES {
            let thunk = self.global(&mangle(label));
            self.place(&thunk);
            self.emit("push rbp");
            self.emit("mov rbp, rsp");
            for i in 0..arity {
                let offset = 16 + 16 * (arity - 1 - i);
                self.emit(&format!("mov {}, qword ptr [rbp + {}]", ARGUMENTS[i], offset));
            }
            self.call(function);
            self.emit("pop rbp");
            self.emit("ret");
        }
    }

    fn function(&mut self, f: &Function) {
        let name = self.global(&mangle(&f.name));
        let n = f.params.len() as i64;
        let mut slots: HashMap<&str, i64> = HashMap::new();
        for (i, param) in f.params.iter().enumerate() {
            slots.insert(param, 16 + 16 * (n - 1 - i as i64));
        }
        for (k, local) in f.locals.iter().enumerate() {
            slots.insert(local, -8 * (k as i64 + 1));
        }
        let frame_size = (8 * f.locals.len() as u64 + 15) & !15;

        if f.name == ENTRY {
            writeln!(self.t, "        .globl {}", name).unwrap();
        }
        self.place(&name);
        self.emit("push rbp");
        self.emit("mov rbp, rsp");
        if frame_size > 0 {
            self.emit(&format!("sub rsp, {}", frame_size));
        }
        // Zeroed locals: old values in the stack are not taken for roots.
        for k in 0..f.locals.len() {
            self.emit(&format!("mov qword ptr {}, 0", frame(-8 * (k as i64 + 1))));
        }

        // The depth of calls, and a safepoint.
        let ok = self.label();
        let depth = self.global("rt_depth");
        self.emit(&format!("inc qword ptr [rip + {}]", depth));
        self.emit(&format!("cmp qword ptr [rip + {}], 10000", depth));
        self.emit(&format!("jle {}", ok));
        self.call("rt_stack_overflow");
        self.place(&ok);
        self.safepoint();

        let mut frame = Frame {
            name: name.clone(),
            slots,
            pending: 0,
        };
        for instr in &f.body {
            if let Some(span) = &instr.span {
                self.span(span.start, span.end);
            }
            self.instr(&mut frame, &instr.kind);
        }

        self.constant("rax", NULL_WORD);
        self.place(&format!("{}_end", name));
        self.emit(&format!("dec qword ptr [rip + {}]", depth));
        self.emit("mov rsp, rbp");
        self.emit("pop rbp");
        self.emit("ret");
    }

    fn pop_params(&mut self, frame: &mut Frame) {
        if frame.pending > 0 {
            self.emit(&format!("add rsp, {}", 16 * frame.pending));
        }
        frame.pending = 0;
    }

    fn instr(&mut self, f: &mut Frame, kind: &InstrKind) {
        match kind {
            InstrKind::Assign { dst, src } => {
                self.load("rax", f.slot(src));
                self.store("rax", f.slot(dst));
            }
            InstrKind::Number { dst, value } => {
                let bits = if value.is_nan() { CANONICAL_NAN } else { value.to_bits() };
                self.constant("rax", bits);
                self.store("rax", f.slot(dst));
            }
            InstrKind::Boolean { dst, value } => {
                self.constant("rax", BOOLEAN_TAG | *value as u64);
                self.store("rax", f.slot(dst));
            }
            InstrKind::Null { dst } => {
                self.constant("rax", NULL_WORD);
                self.store("rax", f.slot(dst));
            }
            InstrKind::Load { dst, label } => {
                let symbol = self.global(&format!("hs_{}", label));
                self.address("rax", &symbol);
                self.constant("rcx", POINTER_TAG);
                self.emit("or rax, rcx");
                self.store("rax", f.slot(dst));
            }
            InstrKind::Binary { dst, op, lhs, rhs } => self.binary(f, dst, *op, lhs, rhs),
            InstrKind::Unary { dst, op, src } => {
                self.load("rax", f.slot(src));
                match op {
                    UnaryOp::Negate => {
                        self.check_number();
                        self.load("rax", f.slot(src));
                        self.emit("btc rax, 63");
                    }
                    UnaryOp::Not => {
                        self.check_boolean();
                        self.load("rax", f.slot(src));
                        self.emit("xor rax, 1");
                    }
                }
                self.store("rax", f.slot(dst));
            }
            InstrKind::Same { dst, lhs, rhs } => {
                self.load("rdi", f.slot(lhs));
                self.load("rsi", f.slot(rhs));
                self.call("rt_same");
                self.tag_boolean();
                self.store("rax", f.slot(dst));
            }
            InstrKind::Label(label) => {
                self.place(&format!("{}_{}", f.name, label));
                self.safepoint();
            }
            InstrKind::Goto(label) => self.emit(&format!("jmp {}_{}", f.name, label)),
            InstrKind::IfGoto { cond, label } => {
                self.load("rax", f.slot(cond));
                self.check_boolean();
                self.load("rax", f.slot(cond));
                self.emit("test rax, 1");
                self.emit(&format!("jnz {}_{}", f.name, label));
            }
            InstrKind::Return(value) => {
                self.load("rax", f.slot(value));
                self.emit(&format!("jmp {}_end", f.name));
            }
            InstrKind::Param(value) => {
                self.load("rax", f.slot(value));
                self.emit("sub rsp, 16");
                self.emit("mov qword ptr [rsp], rax");
                self.emit("mov qword ptr [rsp + 8], 0");
                f.pending += 1;
            }
            InstrKind::Call { dst, function } => {
                let symbol = self.global(&mangle(function));
                self.emit(&format!("call {}", symbol));
                self.pop_params(f);
                self.store("rax", f.slot(dst));
            }
            InstrKind::VCall { dst, method, .. } => {
                let receiver = 16 * (f.pending - 1);
                self.emit(&format!("mov rdi, qword ptr [rsp + {}]", receiver));
                self.emit(&format!("mov rsi, {}", self.tables.method_ids[method]));
                self.call("rt_dispatch");
                self.emit("call rax");
                self.pop_params(f);
                self.store("rax", f.slot(dst));
            }
            InstrKind::Allocate { dst, type_name } => {
                let descriptor = type_label(type_name, self.p);
                self.address("rdi", &descriptor);
                self.call("rt_new_object");
                self.store("rax", f.slot(dst));
            }
            InstrKind::GetAttr { dst, object, attribute } => {
                let offset = 8 + 8 * self.tables.attributes[attribute];
                self.load("rcx", f.slot(object));
                self.emit("shl rcx, 16");
                self.emit("shr rcx, 16");
                self.emit(&format!("mov rax, qword ptr [rcx + {}]", offset));
                self.store("rax", f.slot(dst));
            }
            InstrKind::SetAttr { object, attribute, value } => {
                let offset = 8 + 8 * self.tables.attributes[attribute];
                self.load("rcx", f.slot(object));
                self.emit("shl rcx, 16");
                self.emit("shr rcx, 16");
                self.load("rax", f.slot(value));
                self.emit(&format!("mov qword ptr [rcx + {}], rax", offset));
            }
            InstrKind::Array { dst, type_name, size } => {
                let descriptor = type_label(type_name, self.p);
                self.address("rdi", &descriptor);
                self.load("rsi", f.slot(size));
                self.call("rt_new_vector");
                self.store("rax", f.slot(dst));
            }
            InstrKind::GetIndex { dst, vector, index } => {
                self.load("rdi", f.slot(vector));
                self.load("rsi", f.slot(index));
                self.call("rt_index");
                self.emit("mov rax, qword ptr [rax]");
                self.store("rax", f.slot(dst));
            }
            InstrKind::SetIndex { vector, index, value } => {
                self.load("rdi", f.slot(vector));
                self.load("rsi", f.slot(index));
                self.call("rt_index");
                self.load("rcx", f.slot(value));
                self.emit("mov qword ptr [rax], rcx");
            }
            InstrKind::Length { dst, vector } => {
                self.load("rdi", f.slot(vector));
                self.call("rt_length");
                self.store("rax", f.slot(dst));
            }
            InstrKind::IsType { dst, value, type_name } => {
                self.load("rdi", f.slot(value));
                self.emit(&format!("mov rsi, {}", self.tables.type_ids[type_name]));
                self.call("rt_conforms");
                self.tag_boolean();
                self.store("rax", f.slot(dst));
            }
            InstrKind::Cast { dst, value, type_name } => {
                let id = self.tables.type_ids[type_name];
                self.load("rdi", f.slot(value));
                self.emit(&format!("mov rsi, {}", id));
                let name = self.global(&format!("htn_{}", id));
                self.address("rdx", &name);
                self.call("rt_cast");
                self.load("rax", f.slot(value));
                self.store("rax", f.slot(dst));
            }
            InstrKind::Print(value) => {
                self.load("rdi", f.slot(value));
                self.call("rt_print");
            }
        }
    }

    fn binary(&mut self, f: &mut Frame, dst: &str, op: BinaryOp, lhs: &str, rhs: &str) {
        let (a, b, d) = (f.slot(lhs), f.slot(rhs), f.slot(dst));

        if let BinaryOp::Equal | BinaryOp::NotEqual = op {
            self.load("rdi", a);
            self.load("rsi", b);
            self.call("rt_same");
            if op == BinaryOp::NotEqual {
                self.emit("xor rax, 1");
            }
            self.tag_boolean();
            self.store("rax", d);
            return;
        }

        self.load("rax", a);
        self.check_number();
        self.load("rax", b);
        self.check_number();
        self.emit(&format!("movsd xmm0, qword ptr {}", frame(a)));
        self.emit(&format!("movsd xmm1, qword ptr {}", frame(b)));

        let arithmetic = match op {
            BinaryOp::Add => Some("addsd xmm0, xmm1".to_string()),
            BinaryOp::Subtract => Some("subsd xmm0, xmm1".to_string()),
            BinaryOp::Multiply => Some("mulsd xmm0, xmm1".to_string()),
            BinaryOp::Divide => Some("divsd xmm0, xmm1".to_string()),
            BinaryOp::Power => Some(format!("call {}", self.global("rt_pow"))),
            BinaryOp::Modulus => Some(format!("call {}", self.global("rt_mod"))),
            _ => None,
        };
        if let Some(code) = arithmetic {
            self.emit(&code);
            // A canonical NaN, so it is never taken for a tag.
            let ok = self.label();
            self.emit("ucomisd xmm0, xmm0");
            self.emit(&format!("jnp {}", ok));
            self.constant("rcx", CANONICAL_NAN);
            self.emit("movq xmm0, rcx");
            self.place(&ok);
            self.emit(&format!("movsd qword ptr {}, xmm0", frame(d)));
            return;
        }

        // Unordered comparisons (with NaN) set CF, so `a` and `ae` are false.
        let (first, second, set) = match op {
            BinaryOp::Less => ("xmm1", "xmm0", "seta"),
            BinaryOp::LessEqual => ("xmm1", "xmm0", "setae"),
            BinaryOp::Greater => ("xmm0", "xmm1", "seta"),
            BinaryOp::GreaterEqual => ("xmm0", "xmm1", "setae"),
            _ => unreachable!(),
        };
        self.emit(&format!("ucomisd {}, {}", first, second));
        self.emit(&format!("{} al", set));
        self.emit("movzx eax, al");
        self.tag_boolean();
        self.store("rax", d);
    }
}

//! CIL to ARM64 assembly for macOS (Mach-O).
//!
//! A word is a 64-bit register. Locals live at fixed offsets below `x29`,
//! zeroed in the prologue. Calls between HULK functions push every argument
//! in 16 bytes (the word and zero padding), so `sp` stays 16-aligned as ARM64
//! requires: argument `i` of `n` is at `x29 + 16 + 16 * (n - 1 - i)`, and the
//! result comes in `x0`. The runtime in C is called with the platform ABI;
//! the natives of the CIL get thunks that move their arguments from the
//! stack to registers.
//!
//! Only `x0`-`x16` and `d0`-`d1` are used, so a HULK function preserves every
//! register the C ABI asks to preserve, and C can call it (`rt_call1`).

use crate::hulk_cil::ir::{BinaryOp, Function, InstrKind, Program, UnaryOp, ENTRY};
use crate::hulk_mips::codegen::mangle;
use crate::hulk_native::tables::{
    type_label, Tables, BOOLEAN_TAG, CANONICAL_NAN, NATIVES, NULL_WORD,
};
use std::collections::HashMap;
use std::fmt::Write;

/// Symbols get an underscore in Mach-O.
const P: &str = "_";

pub fn generate(program: &Program, heap_size: usize, gc_stress: bool) -> String {
    let tables = Tables::new(program);
    let mut g = Generator {
        tables: &tables,
        t: String::new(),
        labels: 0,
    };

    writeln!(g.t, "        .text").unwrap();
    writeln!(g.t, "        .p2align 2").unwrap();
    g.runtime_glue();
    for f in &program.functions {
        g.function(f);
    }

    format!("{}\n{}", g.t, tables.data(program, P, heap_size, gc_stress))
}

struct Generator<'t> {
    tables: &'t Tables,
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
        format!("L{}", self.labels)
    }

    /// `ldr`/`str` of a register at `x29 + offset`, with a scratch register
    /// for offsets that do not fit the instruction.
    fn memory(&mut self, op: &str, reg: &str, offset: i64) {
        if (-256..=255).contains(&offset) || (offset >= 0 && offset % 8 == 0 && offset <= 32760) {
            self.emit(&format!("{} {}, [x29, #{}]", op, reg, offset));
        } else {
            self.constant("x16", offset as u64);
            self.emit("add x16, x29, x16");
            self.emit(&format!("{} {}, [x16]", op, reg));
        }
    }

    fn load(&mut self, reg: &str, offset: i64) {
        self.memory("ldr", reg, offset);
    }

    fn store(&mut self, reg: &str, offset: i64) {
        self.memory("str", reg, offset);
    }

    /// Any 64-bit constant, 16 bits at a time.
    fn constant(&mut self, reg: &str, value: u64) {
        self.emit(&format!("movz {}, #{}", reg, value & 0xFFFF));
        for shift in [16, 32, 48] {
            let part = (value >> shift) & 0xFFFF;
            if part != 0 {
                self.emit(&format!("movk {}, #{}, lsl #{}", reg, part, shift));
            }
        }
    }

    fn address(&mut self, reg: &str, symbol: &str) {
        self.emit(&format!("adrp {}, {}@PAGE", reg, symbol));
        self.emit(&format!("add {}, {}, {}@PAGEOFF", reg, reg, symbol));
    }

    fn call(&mut self, function: &str) {
        self.emit(&format!("bl {}{}", P, function));
    }

    /// Fails unless `x0` is a Number: its tag is not 0xFFF9 to 0xFFFB.
    fn check_number(&mut self) {
        let ok = self.label();
        self.emit("lsr x9, x0, #48");
        self.emit("mov x10, #0xFFF9");
        self.emit("sub x9, x9, x10");
        self.emit("cmp x9, #2");
        self.emit(&format!("b.hi {}", ok));
        self.call("rt_not_number");
        writeln!(self.t, "{}:", ok).unwrap();
    }

    fn check_boolean(&mut self) {
        let ok = self.label();
        self.emit("lsr x9, x0, #48");
        self.emit("mov x10, #0xFFF9");
        self.emit("cmp x9, x10");
        self.emit(&format!("b.eq {}", ok));
        self.call("rt_not_boolean");
        writeln!(self.t, "{}:", ok).unwrap();
    }

    /// Turns the 0 or 1 in `x0` into a Boolean.
    fn tag_boolean(&mut self) {
        self.emit(&format!("movk x0, #{}, lsl #48", BOOLEAN_TAG >> 48));
    }

    /// Records the span of the next instruction that can fail.
    fn span(&mut self, start: usize, end: usize) {
        self.constant("x9", start as u64);
        self.constant("x10", end as u64);
        self.address("x11", &format!("{}rt_span", P));
        self.emit("stp x9, x10, [x11]");
    }

    /// Collects if the runtime asked for it.
    fn safepoint(&mut self) {
        let go = self.label();
        self.address("x9", &format!("{}rt_gc_pending", P));
        self.emit("ldr x9, [x9]");
        self.emit(&format!("cbz x9, {}", go));
        self.call("rt_safepoint");
        writeln!(self.t, "{}:", go).unwrap();
    }

    // The trampoline C uses to call a HULK function, and the thunks of the
    // natives.
    fn runtime_glue(&mut self) {
        writeln!(self.t, "        .globl {}rt_call1", P).unwrap();
        writeln!(self.t, "{}rt_call1:", P).unwrap();
        self.emit("stp x29, x30, [sp, #-16]!");
        self.emit("mov x29, sp");
        self.emit("stp x1, xzr, [sp, #-16]!");
        self.emit("blr x0");
        self.emit("mov sp, x29");
        self.emit("ldp x29, x30, [sp], #16");
        self.emit("ret");

        for (label, function, arity) in NATIVES {
            writeln!(self.t, "{}{}:", P, mangle(label)).unwrap();
            self.emit("stp x29, x30, [sp, #-16]!");
            self.emit("mov x29, sp");
            for i in 0..arity {
                let offset = 16 + 16 * (arity - 1 - i);
                self.emit(&format!("ldr x{}, [x29, #{}]", i, offset));
            }
            self.call(function);
            self.emit("ldp x29, x30, [sp], #16");
            self.emit("ret");
        }
    }

    fn function(&mut self, f: &Function) {
        let name = format!("{}{}", P, mangle(&f.name));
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
        writeln!(self.t, "{}:", name).unwrap();
        self.emit("stp x29, x30, [sp, #-16]!");
        self.emit("mov x29, sp");
        if frame_size > 0 {
            self.constant("x16", frame_size);
            self.emit("sub sp, sp, x16");
        }
        // Zeroed locals: old values in the stack are not taken for roots.
        for k in 0..f.locals.len() {
            self.store("xzr", -8 * (k as i64 + 1));
        }

        // The depth of calls, and a safepoint.
        let ok = self.label();
        self.address("x9", &format!("{}rt_depth", P));
        self.emit("ldr x10, [x9]");
        self.emit("add x10, x10, #1");
        self.emit("str x10, [x9]");
        self.emit("mov x11, #10000");
        self.emit("cmp x10, x11");
        self.emit(&format!("b.le {}", ok));
        self.call("rt_stack_overflow");
        writeln!(self.t, "{}:", ok).unwrap();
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

        self.constant("x0", NULL_WORD);
        writeln!(self.t, "{}_end:", name).unwrap();
        self.address("x9", &format!("{}rt_depth", P));
        self.emit("ldr x10, [x9]");
        self.emit("sub x10, x10, #1");
        self.emit("str x10, [x9]");
        self.emit("mov sp, x29");
        self.emit("ldp x29, x30, [sp], #16");
        self.emit("ret");
    }

    fn pop_params(&mut self, frame: &mut Frame) {
        if frame.pending > 0 {
            self.constant("x16", 16 * frame.pending as u64);
            self.emit("add sp, sp, x16");
        }
        frame.pending = 0;
    }

    fn instr(&mut self, f: &mut Frame, kind: &InstrKind) {
        match kind {
            InstrKind::Assign { dst, src } => {
                self.load("x0", f.slot(src));
                self.store("x0", f.slot(dst));
            }
            InstrKind::Number { dst, value } => {
                let bits = if value.is_nan() { CANONICAL_NAN } else { value.to_bits() };
                self.constant("x0", bits);
                self.store("x0", f.slot(dst));
            }
            InstrKind::Boolean { dst, value } => {
                self.constant("x0", BOOLEAN_TAG | *value as u64);
                self.store("x0", f.slot(dst));
            }
            InstrKind::Null { dst } => {
                self.constant("x0", NULL_WORD);
                self.store("x0", f.slot(dst));
            }
            InstrKind::Load { dst, label } => {
                self.address("x0", &format!("{}hs_{}", P, label));
                self.emit("movk x0, #0xFFFA, lsl #48");
                self.store("x0", f.slot(dst));
            }
            InstrKind::Binary { dst, op, lhs, rhs } => self.binary(f, dst, *op, lhs, rhs),
            InstrKind::Unary { dst, op, src } => {
                self.load("x0", f.slot(src));
                match op {
                    UnaryOp::Negate => {
                        self.check_number();
                        self.load("x0", f.slot(src));
                        self.emit("eor x0, x0, #0x8000000000000000");
                    }
                    UnaryOp::Not => {
                        self.check_boolean();
                        self.load("x0", f.slot(src));
                        self.emit("eor x0, x0, #1");
                    }
                }
                self.store("x0", f.slot(dst));
            }
            InstrKind::Same { dst, lhs, rhs } => {
                self.load("x0", f.slot(lhs));
                self.load("x1", f.slot(rhs));
                self.call("rt_same");
                self.tag_boolean();
                self.store("x0", f.slot(dst));
            }
            InstrKind::Label(label) => {
                writeln!(self.t, "{}_{}:", f.name, label).unwrap();
                self.safepoint();
            }
            InstrKind::Goto(label) => self.emit(&format!("b {}_{}", f.name, label)),
            InstrKind::IfGoto { cond, label } => {
                self.load("x0", f.slot(cond));
                self.check_boolean();
                self.load("x0", f.slot(cond));
                self.emit("tst x0, #1");
                self.emit(&format!("b.ne {}_{}", f.name, label));
            }
            InstrKind::Return(value) => {
                self.load("x0", f.slot(value));
                self.emit(&format!("b {}_end", f.name));
            }
            InstrKind::Param(value) => {
                self.load("x0", f.slot(value));
                self.emit("stp x0, xzr, [sp, #-16]!");
                f.pending += 1;
            }
            InstrKind::Call { dst, function } => {
                self.emit(&format!("bl {}{}", P, mangle(function)));
                self.pop_params(f);
                self.store("x0", f.slot(dst));
            }
            InstrKind::VCall { dst, method, .. } => {
                let receiver = 16 * (f.pending as u64 - 1);
                self.constant("x16", receiver);
                self.emit("ldr x0, [sp, x16]");
                self.constant("x1", self.tables.method_ids[method] as u64);
                self.call("rt_dispatch");
                self.emit("mov x16, x0");
                self.emit("blr x16");
                self.pop_params(f);
                self.store("x0", f.slot(dst));
            }
            InstrKind::Allocate { dst, type_name } => {
                self.address("x0", &type_label(type_name, P));
                self.call("rt_new_object");
                self.store("x0", f.slot(dst));
            }
            InstrKind::GetAttr { dst, object, attribute } => {
                let offset = 8 + 8 * self.tables.attributes[attribute];
                self.load("x9", f.slot(object));
                self.emit("and x9, x9, #0xffffffffffff");
                self.emit(&format!("ldr x0, [x9, #{}]", offset));
                self.store("x0", f.slot(dst));
            }
            InstrKind::SetAttr { object, attribute, value } => {
                let offset = 8 + 8 * self.tables.attributes[attribute];
                self.load("x9", f.slot(object));
                self.emit("and x9, x9, #0xffffffffffff");
                self.load("x0", f.slot(value));
                self.emit(&format!("str x0, [x9, #{}]", offset));
            }
            InstrKind::Array { dst, type_name, size } => {
                self.address("x0", &type_label(type_name, P));
                self.load("x1", f.slot(size));
                self.call("rt_new_vector");
                self.store("x0", f.slot(dst));
            }
            InstrKind::GetIndex { dst, vector, index } => {
                self.load("x0", f.slot(vector));
                self.load("x1", f.slot(index));
                self.call("rt_index");
                self.emit("ldr x0, [x0]");
                self.store("x0", f.slot(dst));
            }
            InstrKind::SetIndex { vector, index, value } => {
                self.load("x0", f.slot(vector));
                self.load("x1", f.slot(index));
                self.call("rt_index");
                self.emit("mov x9, x0");
                self.load("x0", f.slot(value));
                self.emit("str x0, [x9]");
            }
            InstrKind::Length { dst, vector } => {
                self.load("x0", f.slot(vector));
                self.call("rt_length");
                self.store("x0", f.slot(dst));
            }
            InstrKind::IsType { dst, value, type_name } => {
                self.load("x0", f.slot(value));
                self.constant("x1", self.tables.type_ids[type_name] as u64);
                self.call("rt_conforms");
                self.tag_boolean();
                self.store("x0", f.slot(dst));
            }
            InstrKind::Cast { dst, value, type_name } => {
                let id = self.tables.type_ids[type_name];
                self.load("x0", f.slot(value));
                self.constant("x1", id as u64);
                self.address("x2", &format!("{}htn_{}", P, id));
                self.call("rt_cast");
                self.load("x0", f.slot(value));
                self.store("x0", f.slot(dst));
            }
            InstrKind::Print(value) => {
                self.load("x0", f.slot(value));
                self.call("rt_print");
            }
        }
    }

    fn binary(&mut self, f: &mut Frame, dst: &str, op: BinaryOp, lhs: &str, rhs: &str) {
        let (a, b, d) = (f.slot(lhs), f.slot(rhs), f.slot(dst));

        if let BinaryOp::Equal | BinaryOp::NotEqual = op {
            self.load("x0", a);
            self.load("x1", b);
            self.call("rt_same");
            if op == BinaryOp::NotEqual {
                self.emit("eor x0, x0, #1");
            }
            self.tag_boolean();
            self.store("x0", d);
            return;
        }

        self.load("x0", a);
        self.check_number();
        self.load("x0", b);
        self.check_number();
        self.load("d0", a);
        self.load("d1", b);

        let arithmetic = match op {
            BinaryOp::Add => Some("fadd d0, d0, d1"),
            BinaryOp::Subtract => Some("fsub d0, d0, d1"),
            BinaryOp::Multiply => Some("fmul d0, d0, d1"),
            BinaryOp::Divide => Some("fdiv d0, d0, d1"),
            BinaryOp::Power => Some("bl _rt_pow"),
            BinaryOp::Modulus => Some("bl _rt_mod"),
            _ => None,
        };
        if let Some(code) = arithmetic {
            self.emit(code);
            // A canonical NaN, so it is never taken for a tag.
            let ok = self.label();
            self.emit("fcmp d0, d0");
            self.emit(&format!("b.vc {}", ok));
            self.constant("x9", CANONICAL_NAN);
            self.emit("fmov d0, x9");
            writeln!(self.t, "{}:", ok).unwrap();
            self.store("d0", d);
            return;
        }

        // Unordered comparisons (with NaN) are false.
        let condition = match op {
            BinaryOp::Less => "mi",
            BinaryOp::LessEqual => "ls",
            BinaryOp::Greater => "gt",
            BinaryOp::GreaterEqual => "ge",
            _ => unreachable!(),
        };
        self.emit("fcmp d0, d1");
        self.emit(&format!("cset x0, {}", condition));
        self.tag_boolean();
        self.store("x0", d);
    }
}

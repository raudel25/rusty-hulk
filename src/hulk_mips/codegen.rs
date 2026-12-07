//! CIL to MIPS32 assembly for SPIM.
//!
//! Every value is a 64-bit word stored in 8 bytes, little-endian: the low half
//! at +0 and the high half, which holds the NaN-boxing tag, at +4. Locals live
//! in the frame at fixed offsets from `$fp`, so no register allocation is
//! needed: every instruction loads its operands, computes and stores.
//!
//! Calls push their arguments with `PARAM` (8 bytes each, the first one at the
//! highest address), the callee finds argument `i` of `n` at
//! `8 + 8 * (n - 1 - i)($fp)`, returns its value in `$v0` (low) and `$v1`
//! (high), and the caller pops the arguments.

use crate::hulk_cil::ir::{natives, BinaryOp, Function, InstrKind, Program, TypeDef, UnaryOp};
use crate::hulk_semantic_check::builtins::{
    EQUALS_FUNCTION, HASH_FUNCTION, TO_STRING_FUNCTION,
};
use std::collections::HashMap;
use std::fmt::Write;

pub const BOOLEAN_TAG: u32 = 0xFFF9_0000;
pub const POINTER_TAG: u32 = 0xFFFA_0000;
pub const NULL_TAG: u32 = 0xFFFB_0000;

/// Kinds of heap objects, recorded in their type descriptor.
const KIND_OBJECT: u32 = 0;
const KIND_FUNCTION: u32 = 1;
const KIND_STRING: u32 = 2;
const KIND_VECTOR: u32 = 3;

/// The runtime, written by hand.
const RUNTIME: &str = include_str!("runtime.s");

/// The CIL natives that the runtime implements.
const NATIVES: [&str; 18] = [
    natives::OBJECT_TO_STRING,
    natives::OBJECT_HASH,
    natives::OBJECT_EQUALS,
    natives::STRING_SIZE,
    natives::VECTOR_SIZE,
    natives::VECTOR_NEXT,
    natives::VECTOR_CURRENT,
    natives::VECTOR_GET_INDEX,
    natives::SQRT,
    natives::SIN,
    natives::COS,
    natives::EXP,
    natives::LOG,
    natives::RAND,
    natives::CONCAT,
    natives::CONCAT_SPACE,
    natives::IS_VECTOR,
    natives::PUSH,
];

/// A label made only of `[A-Za-z0-9_]`. The mapping is injective: `_` is
/// always followed by a code (`__` for `_`, `_d` for `.`, `_S` for `$`...).
pub fn mangle(name: &str) -> String {
    let mut out = String::from("h_");
    for c in name.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' => out.push(c),
            '_' => out.push_str("__"),
            '.' => out.push_str("_d"),
            '$' => out.push_str("_S"),
            '[' => out.push_str("_l"),
            ']' => out.push_str("_r"),
            '*' => out.push_str("_a"),
            ' ' => out.push_str("_s"),
            _ => write!(out, "_x{:x}_", c as u32).unwrap(),
        }
    }
    out
}

/// The label of a string literal of `.DATA`.
fn data_label(label: &str) -> String {
    format!("hs_{}", label)
}

fn type_label(name: &str) -> String {
    format!("ht{}", &mangle(name)[1..])
}

/// Options of the generated program.
pub struct Options {
    /// Bytes of the arena of the heap.
    pub heap_size: usize,
    /// Collect at every safepoint after an allocation.
    pub gc_stress: bool,
}

pub fn generate(program: &Program, options: &Options) -> String {
    let mut generator = Generator::new(program);
    generator.text.push_str("        .text\n");
    writeln!(generator.data, "        .data").unwrap();
    writeln!(generator.data, "rt_heap_size: .word {}", options.heap_size).unwrap();
    writeln!(generator.data, "rt_gc_stress: .word {}", options.gc_stress as u32).unwrap();
    generator.data();
    for function in &program.functions {
        generator.function(function);
    }
    format!("{}\n{}\n{}", generator.data, generator.text, RUNTIME)
}

struct Generator<'p> {
    program: &'p Program,
    data: String,
    text: String,
    /// The position of every attribute label in the objects that have it.
    attributes: HashMap<&'p str, usize>,
    type_ids: HashMap<String, usize>,
    method_ids: HashMap<String, usize>,
    /// Counter for the labels of comparisons.
    labels: usize,
}

impl<'p> Generator<'p> {
    fn new(program: &'p Program) -> Self {
        let mut attributes = HashMap::new();
        for t in &program.types {
            for (i, attribute) in t.attributes.iter().enumerate() {
                attributes.insert(attribute.as_str(), i);
            }
        }

        let mut type_names: Vec<String> = vec![];
        let add_type = |name: &str, names: &mut Vec<String>| {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        };
        for t in &program.types {
            add_type(&t.name, &mut type_names);
            for c in &t.conforms {
                add_type(c, &mut type_names);
            }
        }
        for f in &program.functions {
            for instr in &f.body {
                if let InstrKind::IsType { type_name, .. } | InstrKind::Cast { type_name, .. } = &instr.kind {
                    add_type(type_name, &mut type_names);
                }
            }
        }
        let type_ids = type_names.into_iter().enumerate().map(|(i, n)| (n, i)).collect();

        // The methods of Object have fixed ids, which the runtime uses.
        let mut method_names: Vec<String> = [TO_STRING_FUNCTION, EQUALS_FUNCTION, HASH_FUNCTION]
            .iter()
            .map(|m| m.to_string())
            .collect();
        let mut others: Vec<String> = vec![];
        for t in &program.types {
            others.extend(t.methods.iter().map(|(name, _)| name.clone()));
        }
        for f in &program.functions {
            for instr in &f.body {
                if let InstrKind::VCall { method, .. } = &instr.kind {
                    others.push(method.clone());
                }
            }
        }
        others.sort();
        others.dedup();
        for m in others {
            if !method_names.contains(&m) {
                method_names.push(m);
            }
        }
        let method_ids = method_names.into_iter().enumerate().map(|(i, n)| (n, i)).collect();

        Generator {
            program,
            data: String::new(),
            text: String::new(),
            attributes,
            type_ids,
            method_ids,
            labels: 0,
        }
    }

    // Data

    fn data(&mut self) {
        let d = &mut self.data;
        writeln!(d, "        .data").unwrap();
        writeln!(d, "        .align 3").unwrap();

        // Method names, for the errors of the dispatch.
        let mut methods: Vec<(&String, &usize)> = self.method_ids.iter().collect();
        methods.sort_by_key(|(_, id)| **id);
        writeln!(d, "rt_method_count: .word {}", methods.len()).unwrap();
        writeln!(d, "rt_method_names:").unwrap();
        for (_, id) in &methods {
            writeln!(d, "        .word hm_{}", id).unwrap();
        }
        for (name, id) in &methods {
            writeln!(d, "hm_{}:   {}", id, string_directive(name)).unwrap();
        }

        // Type names, for the errors of CAST.
        let mut types: Vec<(&String, &usize)> = self.type_ids.iter().collect();
        types.sort_by_key(|(_, id)| **id);
        for (name, id) in &types {
            writeln!(d, "htn_{}:  {}", id, string_directive(name)).unwrap();
        }
        writeln!(d, "        .align 2").unwrap();

        for t in &self.program.types {
            self.type_descriptor(t);
        }

        for (label, value) in &self.program.data {
            let d = &mut self.data;
            writeln!(d, "        .align 3").unwrap();
            writeln!(d, "{}:", data_label(label)).unwrap();
            writeln!(d, "        .word ht_String, {}", value.len()).unwrap();
            writeln!(d, "        {}", string_directive(value)).unwrap();
        }
    }

    /// `[display name, kind, attribute count, conforms list, type id, vtable…]`
    fn type_descriptor(&mut self, t: &TypeDef) {
        let id = self.type_ids[&t.name];
        let kind = if t.signature.is_some() {
            KIND_FUNCTION
        } else if t.name == "String" {
            KIND_STRING
        } else if t.name.ends_with("[]") {
            KIND_VECTOR
        } else {
            KIND_OBJECT
        };

        // Methods without an implementation stay empty, and calling them is
        // an error of the dispatch.
        let mut vtable = vec!["0".to_string(); self.method_ids.len()];
        for (name, label) in &t.methods {
            let implemented = NATIVES.contains(&label.as_str())
                || self.program.functions.iter().any(|f| &f.name == label);
            if implemented {
                vtable[self.method_ids[name]] = mangle(label);
            }
        }
        let conforms: Vec<String> = t
            .conforms
            .iter()
            .map(|c| self.type_ids[c].to_string())
            .chain(std::iter::once("-1".to_string()))
            .collect();
        let display = t.signature.clone().unwrap_or_else(|| t.name.clone());

        let d = &mut self.data;
        let label = type_label(&t.name);
        writeln!(d, "        .align 3").unwrap();
        writeln!(d, "{}:", label).unwrap();
        writeln!(d, "        .word {}_name, {}, {}, {}_conforms, {}", label, kind, t.attributes.len(), label, id).unwrap();
        writeln!(d, "        .word {}", vtable.join(", ")).unwrap();
        writeln!(d, "{}_conforms: .word {}", label, conforms.join(", ")).unwrap();
        writeln!(d, "{}_name: {}", label, string_directive(&display)).unwrap();
        writeln!(d, "        .align 2").unwrap();
    }

    // Code

    fn function(&mut self, f: &'p Function) {
        let name = mangle(&f.name);
        let n = f.params.len();
        let mut slots: HashMap<&str, i32> = HashMap::new();
        for (i, param) in f.params.iter().enumerate() {
            slots.insert(param, 8 + 8 * (n - 1 - i) as i32);
        }
        for (k, local) in f.locals.iter().enumerate() {
            slots.insert(local, -8 * (k as i32 + 1));
        }

        let t = &mut self.text;
        writeln!(t, "\n{}:", name).unwrap();
        writeln!(t, "        addiu $sp, $sp, -8").unwrap();
        writeln!(t, "        sw $ra, 4($sp)").unwrap();
        writeln!(t, "        sw $fp, 0($sp)").unwrap();
        writeln!(t, "        move $fp, $sp").unwrap();
        if !f.locals.is_empty() {
            writeln!(t, "        addiu $sp, $sp, -{}", 8 * f.locals.len()).unwrap();
        }
        // Clear the tags of the locals, so old values left in the stack are
        // not taken for roots by the garbage collector.
        for k in 0..f.locals.len() {
            writeln!(t, "        sw $zero, {}($fp)", -8 * (k as i32 + 1) + 4).unwrap();
        }
        writeln!(t, "        jal rt_enter").unwrap();

        let mut pending = 0;
        let mut cx = FnContext { name: &name, slots, pending: &mut pending };
        for instr in &f.body {
            if let Some(span) = &instr.span {
                emit_span(&mut self.text, span.start, span.end);
            }
            self.instr(&mut cx, &instr.kind);
        }

        let t = &mut self.text;
        writeln!(t, "        li $v0, 0").unwrap();
        writeln!(t, "        li $v1, {}", NULL_TAG).unwrap();
        writeln!(t, "{}_end:", name).unwrap();
        writeln!(t, "        jal rt_leave").unwrap();
        writeln!(t, "        move $sp, $fp").unwrap();
        writeln!(t, "        lw $fp, 0($sp)").unwrap();
        writeln!(t, "        lw $ra, 4($sp)").unwrap();
        writeln!(t, "        addiu $sp, $sp, 8").unwrap();
        writeln!(t, "        jr $ra").unwrap();
    }

    fn instr(&mut self, cx: &mut FnContext, kind: &InstrKind) {
        let t = &mut self.text;
        match kind {
            InstrKind::Assign { dst, src } => {
                load(t, cx.slot(src), "$t0", "$t1");
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::Number { dst, value } => {
                // A canonical NaN, so it is never taken for a tag.
                let bits = if value.is_nan() { 0x7FF8_0000_0000_0000 } else { value.to_bits() };
                writeln!(t, "        li $t0, {}", bits as u32).unwrap();
                writeln!(t, "        li $t1, {}", (bits >> 32) as u32).unwrap();
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::Boolean { dst, value } => {
                writeln!(t, "        li $t0, {}", *value as u32).unwrap();
                writeln!(t, "        li $t1, {}", BOOLEAN_TAG).unwrap();
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::Null { dst } => {
                writeln!(t, "        li $t0, 0").unwrap();
                writeln!(t, "        li $t1, {}", NULL_TAG).unwrap();
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::Load { dst, label } => {
                writeln!(t, "        la $t0, {}", data_label(label)).unwrap();
                writeln!(t, "        li $t1, {}", POINTER_TAG).unwrap();
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::Binary { dst, op, lhs, rhs } => self.binary(cx, dst, *op, lhs, rhs),
            InstrKind::Unary { dst, op, src } => {
                load(t, cx.slot(src), "$a0", "$a1");
                match op {
                    UnaryOp::Negate => {
                        writeln!(t, "        jal rt_check_number").unwrap();
                        writeln!(t, "        l.d $f0, {}($fp)", cx.slot(src)).unwrap();
                        writeln!(t, "        neg.d $f0, $f0").unwrap();
                        writeln!(t, "        s.d $f0, {}($fp)", cx.slot(dst)).unwrap();
                    }
                    UnaryOp::Not => {
                        writeln!(t, "        jal rt_check_boolean").unwrap();
                        load(t, cx.slot(src), "$t0", "$t1");
                        writeln!(t, "        xori $t0, $t0, 1").unwrap();
                        store(t, cx.slot(dst), "$t0", "$t1");
                    }
                }
            }
            InstrKind::Same { dst, lhs, rhs } => {
                load(t, cx.slot(lhs), "$a0", "$a1");
                load(t, cx.slot(rhs), "$a2", "$a3");
                writeln!(t, "        jal rt_same").unwrap();
                store_boolean(t, cx.slot(dst), "$v0");
            }
            InstrKind::Label(label) => {
                // A safepoint: loops start at labels, and between two
                // instructions every live value is in the frame.
                writeln!(t, "{}_{}:", cx.name, label).unwrap();
                writeln!(t, "        lw $t0, rt_gc_pending").unwrap();
                writeln!(t, "        beqz $t0, {}_{}_go", cx.name, label).unwrap();
                writeln!(t, "        jal rt_collect").unwrap();
                writeln!(t, "{}_{}_go:", cx.name, label).unwrap();
            }
            InstrKind::Goto(label) => writeln!(t, "        j {}_{}", cx.name, label).unwrap(),
            InstrKind::IfGoto { cond, label } => {
                load(t, cx.slot(cond), "$a0", "$a1");
                writeln!(t, "        jal rt_check_boolean").unwrap();
                writeln!(t, "        lw $t0, {}($fp)", cx.slot(cond)).unwrap();
                writeln!(t, "        bnez $t0, {}_{}", cx.name, label).unwrap();
            }
            InstrKind::Return(value) => {
                load(t, cx.slot(value), "$v0", "$v1");
                writeln!(t, "        j {}_end", cx.name).unwrap();
            }
            InstrKind::Param(value) => {
                load(t, cx.slot(value), "$t0", "$t1");
                writeln!(t, "        addiu $sp, $sp, -8").unwrap();
                writeln!(t, "        sw $t0, 0($sp)").unwrap();
                writeln!(t, "        sw $t1, 4($sp)").unwrap();
                *cx.pending += 1;
            }
            InstrKind::Call { dst, function } => {
                writeln!(t, "        jal {}", mangle(function)).unwrap();
                pop_params(t, cx);
                store(t, cx.slot(dst), "$v0", "$v1");
            }
            InstrKind::VCall { dst, method, .. } => {
                let receiver = 8 * (*cx.pending as i32 - 1);
                writeln!(t, "        lw $a0, {}($sp)", receiver).unwrap();
                writeln!(t, "        lw $a1, {}($sp)", receiver + 4).unwrap();
                writeln!(t, "        li $a2, {}", self.method_ids[method]).unwrap();
                writeln!(t, "        jal rt_dispatch").unwrap();
                writeln!(t, "        jalr $v0").unwrap();
                pop_params(t, cx);
                store(t, cx.slot(dst), "$v0", "$v1");
            }
            InstrKind::Allocate { dst, type_name } => {
                writeln!(t, "        la $a0, {}", type_label(type_name)).unwrap();
                writeln!(t, "        jal rt_new_object").unwrap();
                writeln!(t, "        li $v1, {}", POINTER_TAG).unwrap();
                store(t, cx.slot(dst), "$v0", "$v1");
            }
            InstrKind::GetAttr { dst, object, attribute } => {
                let offset = 8 + 8 * self.attributes[attribute.as_str()] as i32;
                writeln!(t, "        lw $t2, {}($fp)", cx.slot(object)).unwrap();
                writeln!(t, "        lw $t0, {}($t2)", offset).unwrap();
                writeln!(t, "        lw $t1, {}($t2)", offset + 4).unwrap();
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::SetAttr { object, attribute, value } => {
                let offset = 8 + 8 * self.attributes[attribute.as_str()] as i32;
                writeln!(t, "        lw $t2, {}($fp)", cx.slot(object)).unwrap();
                load(t, cx.slot(value), "$t0", "$t1");
                writeln!(t, "        sw $t0, {}($t2)", offset).unwrap();
                writeln!(t, "        sw $t1, {}($t2)", offset + 4).unwrap();
            }
            InstrKind::Array { dst, type_name, size } => {
                writeln!(t, "        l.d $f0, {}($fp)", cx.slot(size)).unwrap();
                writeln!(t, "        trunc.w.d $f0, $f0").unwrap();
                writeln!(t, "        mfc1 $a1, $f0").unwrap();
                writeln!(t, "        la $a0, {}", type_label(type_name)).unwrap();
                writeln!(t, "        jal rt_new_vector").unwrap();
                writeln!(t, "        li $v1, {}", POINTER_TAG).unwrap();
                store(t, cx.slot(dst), "$v0", "$v1");
            }
            InstrKind::GetIndex { dst, vector, index } => {
                load(t, cx.slot(vector), "$a0", "$a1");
                load(t, cx.slot(index), "$a2", "$a3");
                writeln!(t, "        jal rt_index").unwrap();
                writeln!(t, "        lw $t0, 0($v0)").unwrap();
                writeln!(t, "        lw $t1, 4($v0)").unwrap();
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::SetIndex { vector, index, value } => {
                load(t, cx.slot(vector), "$a0", "$a1");
                load(t, cx.slot(index), "$a2", "$a3");
                writeln!(t, "        jal rt_index").unwrap();
                load(t, cx.slot(value), "$t0", "$t1");
                writeln!(t, "        sw $t0, 0($v0)").unwrap();
                writeln!(t, "        sw $t1, 4($v0)").unwrap();
            }
            InstrKind::Length { dst, vector } => {
                writeln!(t, "        lw $t2, {}($fp)", cx.slot(vector)).unwrap();
                writeln!(t, "        lw $t0, 4($t2)").unwrap();
                writeln!(t, "        mtc1 $t0, $f0").unwrap();
                writeln!(t, "        cvt.d.w $f0, $f0").unwrap();
                writeln!(t, "        s.d $f0, {}($fp)", cx.slot(dst)).unwrap();
            }
            InstrKind::IsType { dst, value, type_name } => {
                load(t, cx.slot(value), "$a0", "$a1");
                writeln!(t, "        li $a2, {}", self.type_ids[type_name]).unwrap();
                writeln!(t, "        jal rt_conforms").unwrap();
                store_boolean(t, cx.slot(dst), "$v0");
            }
            InstrKind::Cast { dst, value, type_name } => {
                let id = self.type_ids[type_name];
                load(t, cx.slot(value), "$a0", "$a1");
                writeln!(t, "        li $a2, {}", id).unwrap();
                writeln!(t, "        la $a3, htn_{}", id).unwrap();
                writeln!(t, "        jal rt_cast").unwrap();
                load(t, cx.slot(value), "$t0", "$t1");
                store(t, cx.slot(dst), "$t0", "$t1");
            }
            InstrKind::Print(value) => {
                load(t, cx.slot(value), "$a0", "$a1");
                writeln!(t, "        jal rt_print").unwrap();
            }
        }
    }

    fn binary(&mut self, cx: &mut FnContext, dst: &str, op: BinaryOp, lhs: &str, rhs: &str) {
        let t = &mut self.text;
        let (a, b, d) = (cx.slot(lhs), cx.slot(rhs), cx.slot(dst));

        if let BinaryOp::Equal | BinaryOp::NotEqual = op {
            load(t, a, "$a0", "$a1");
            load(t, b, "$a2", "$a3");
            writeln!(t, "        jal rt_same").unwrap();
            if op == BinaryOp::NotEqual {
                writeln!(t, "        xori $v0, $v0, 1").unwrap();
            }
            store_boolean(t, d, "$v0");
            return;
        }

        load(t, a, "$a0", "$a1");
        writeln!(t, "        jal rt_check_number").unwrap();
        load(t, b, "$a0", "$a1");
        writeln!(t, "        jal rt_check_number").unwrap();
        writeln!(t, "        l.d $f12, {}($fp)", a).unwrap();
        writeln!(t, "        l.d $f14, {}($fp)", b).unwrap();

        let arithmetic = match op {
            BinaryOp::Add => Some("        add.d $f0, $f12, $f14"),
            BinaryOp::Subtract => Some("        sub.d $f0, $f12, $f14"),
            BinaryOp::Multiply => Some("        mul.d $f0, $f12, $f14"),
            BinaryOp::Divide => Some("        div.d $f0, $f12, $f14"),
            BinaryOp::Power => Some("        jal rt_pow"),
            BinaryOp::Modulus => Some("        jal rt_mod"),
            _ => None,
        };
        if let Some(code) = arithmetic {
            writeln!(t, "{}", code).unwrap();
            writeln!(t, "        jal rt_normalize").unwrap();
            writeln!(t, "        s.d $f0, {}($fp)", d).unwrap();
            return;
        }

        let compare = match op {
            BinaryOp::Less => "c.lt.d $f12, $f14",
            BinaryOp::LessEqual => "c.le.d $f12, $f14",
            BinaryOp::Greater => "c.lt.d $f14, $f12",
            BinaryOp::GreaterEqual => "c.le.d $f14, $f12",
            _ => unreachable!(),
        };
        let done = format!("{}_c{}", cx.name, self.labels);
        self.labels += 1;
        writeln!(t, "        li $v0, 1").unwrap();
        writeln!(t, "        {}", compare).unwrap();
        writeln!(t, "        bc1t {}", done).unwrap();
        writeln!(t, "        li $v0, 0").unwrap();
        writeln!(t, "{}:", done).unwrap();
        store_boolean(t, d, "$v0");
    }
}

struct FnContext<'n, 'p> {
    name: &'n str,
    slots: HashMap<&'p str, i32>,
    /// Arguments pushed since the last call.
    pending: &'n mut usize,
}

impl FnContext<'_, '_> {
    fn slot(&self, local: &str) -> i32 {
        self.slots[local]
    }
}

fn load(t: &mut String, offset: i32, low: &str, high: &str) {
    writeln!(t, "        lw {}, {}($fp)", low, offset).unwrap();
    writeln!(t, "        lw {}, {}($fp)", high, offset + 4).unwrap();
}

fn store(t: &mut String, offset: i32, low: &str, high: &str) {
    writeln!(t, "        sw {}, {}($fp)", low, offset).unwrap();
    writeln!(t, "        sw {}, {}($fp)", high, offset + 4).unwrap();
}

fn store_boolean(t: &mut String, offset: i32, value: &str) {
    writeln!(t, "        li $t1, {}", BOOLEAN_TAG).unwrap();
    writeln!(t, "        sw {}, {}($fp)", value, offset).unwrap();
    writeln!(t, "        sw $t1, {}($fp)", offset + 4).unwrap();
}

fn pop_params(t: &mut String, cx: &mut FnContext) {
    if *cx.pending > 0 {
        writeln!(t, "        addiu $sp, $sp, {}", 8 * *cx.pending).unwrap();
    }
    *cx.pending = 0;
}

/// Records the span of the next instruction that can fail.
fn emit_span(t: &mut String, start: usize, end: usize) {
    writeln!(t, "        li $t9, {}", start).unwrap();
    writeln!(t, "        sw $t9, rt_span_start").unwrap();
    writeln!(t, "        li $t9, {}", end).unwrap();
    writeln!(t, "        sw $t9, rt_span_end").unwrap();
}

/// The directive for a string and its final zero: `.asciiz` when it is
/// printable ASCII, and `.byte` otherwise, since old versions of SPIM do not
/// read other bytes inside strings.
fn string_directive(s: &str) -> String {
    if s.bytes().all(|b| (0x20..=0x7e).contains(&b) || b == b'\n' || b == b'\t' || b == b'\r') {
        return format!(".asciiz {}", asciiz(s));
    }
    let bytes: Vec<String> = s.bytes().chain(std::iter::once(0)).map(|b| b.to_string()).collect();
    format!(".byte {}", bytes.join(", "))
}

/// A string literal for `.asciiz`, with the escapes SPIM understands.
fn asciiz(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

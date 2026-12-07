//! What the ARM64 and x86-64 generators share: the ids of types and methods,
//! the position of every attribute, and the data section with the type
//! descriptors and the string literals.

use crate::hulk_cil::ir::{natives, InstrKind, Program, TypeDef};
use crate::hulk_mips::codegen::mangle;
use crate::hulk_semantic_check::builtins::{EQUALS_FUNCTION, HASH_FUNCTION, TO_STRING_FUNCTION};
use std::collections::HashMap;
use std::fmt::Write;

pub const BOOLEAN_TAG: u64 = 0xFFF9 << 48;
pub const POINTER_TAG: u64 = 0xFFFA << 48;
pub const NULL_WORD: u64 = 0xFFFB << 48;
pub const CANONICAL_NAN: u64 = 0x7FF8 << 48;

/// The natives of the CIL: their label, the C function that implements them
/// and their number of arguments.
pub const NATIVES: [(&str, &str, usize); 18] = [
    (natives::OBJECT_TO_STRING, "rt_native_object_to_string", 1),
    (natives::OBJECT_HASH, "rt_native_object_hash", 1),
    (natives::OBJECT_EQUALS, "rt_native_object_equals", 2),
    (natives::STRING_SIZE, "rt_native_string_size", 1),
    (natives::VECTOR_SIZE, "rt_native_vector_size", 1),
    (natives::VECTOR_NEXT, "rt_native_vector_next", 1),
    (natives::VECTOR_CURRENT, "rt_native_vector_current", 1),
    (natives::VECTOR_GET_INDEX, "rt_native_vector_get_index", 2),
    (natives::SQRT, "rt_native_sqrt", 1),
    (natives::SIN, "rt_native_sin", 1),
    (natives::COS, "rt_native_cos", 1),
    (natives::EXP, "rt_native_exp", 1),
    (natives::LOG, "rt_native_log", 2),
    (natives::RAND, "rt_native_rand", 0),
    (natives::CONCAT, "rt_native_concat", 2),
    (natives::CONCAT_SPACE, "rt_native_concat_space", 2),
    (natives::IS_VECTOR, "rt_native_is_vector", 1),
    (natives::PUSH, "rt_native_push", 2),
];

/// Options of the generated program.
pub struct Options<'s> {
    /// Bytes of the arena of the heap.
    pub heap_size: usize,
    /// Collect at every safepoint after an allocation.
    pub gc_stress: bool,
    /// The source of the program, to report errors by line and column in an
    /// executable; without it, errors are marked for the backend.
    pub source: Option<&'s str>,
}

pub struct Tables {
    pub type_ids: HashMap<String, usize>,
    pub method_ids: HashMap<String, usize>,
    /// The position of every attribute label in the objects that have it.
    pub attributes: HashMap<String, usize>,
}

impl Tables {
    pub fn new(program: &Program) -> Self {
        let mut attributes = HashMap::new();
        for t in &program.types {
            for (i, attribute) in t.attributes.iter().enumerate() {
                attributes.insert(attribute.clone(), i);
            }
        }

        let mut type_names: Vec<String> = vec![];
        let add = |name: &str, names: &mut Vec<String>| {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        };
        for t in &program.types {
            add(&t.name, &mut type_names);
            for c in &t.conforms {
                add(c, &mut type_names);
            }
        }
        for f in &program.functions {
            for instr in &f.body {
                if let InstrKind::IsType { type_name, .. } | InstrKind::Cast { type_name, .. } = &instr.kind {
                    add(type_name, &mut type_names);
                }
            }
        }

        // The methods of Object have the ids 0 to 2, which the runtime uses.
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

        Tables {
            type_ids: type_names.into_iter().enumerate().map(|(i, n)| (n, i)).collect(),
            method_ids: method_names.into_iter().enumerate().map(|(i, n)| (n, i)).collect(),
            attributes,
        }
    }

    /// The data section: options of the runtime, method and type names, type
    /// descriptors and string literals. `p` is the prefix of symbols (`_` in
    /// Mach-O).
    pub fn data(&self, program: &Program, p: &str, options: &Options) -> String {
        let mut d = String::new();
        writeln!(d, "        .data").unwrap();
        writeln!(d, "        .p2align 3").unwrap();
        for (name, value) in [
            ("rt_heap_size", options.heap_size as u64),
            ("rt_gc_stress", options.gc_stress as u64),
        ] {
            writeln!(d, "        .globl {}{}", p, name).unwrap();
            writeln!(d, "{}{}: .quad {}", p, name, value).unwrap();
        }
        // The source, for the errors of an executable built with `hulk build`.
        writeln!(d, "        .globl {}rt_source", p).unwrap();
        match options.source {
            Some(_) => writeln!(d, "{}rt_source: .quad {}rt_source_text", p, p).unwrap(),
            None => writeln!(d, "{}rt_source: .quad 0", p).unwrap(),
        }

        let mut methods: Vec<(&String, &usize)> = self.method_ids.iter().collect();
        methods.sort_by_key(|(_, id)| **id);
        writeln!(d, "        .globl {}rt_method_names", p).unwrap();
        writeln!(d, "{}rt_method_names:", p).unwrap();
        for (_, id) in &methods {
            writeln!(d, "        .quad {}hm_{}", p, id).unwrap();
        }

        for t in &program.types {
            self.type_descriptor(&mut d, program, t, p);
        }

        for (label, value) in &program.data {
            writeln!(d, "        .p2align 3").unwrap();
            writeln!(d, "{}hs_{}:", p, label).unwrap();
            writeln!(d, "        .quad {}ht_String, {}", p, value.len()).unwrap();
            writeln!(d, "        .asciz {}", asciz(value)).unwrap();
        }

        if let Some(source) = options.source {
            writeln!(d, "{}rt_source_text: .asciz {}", p, asciz(source)).unwrap();
        }
        // Names, after every 8-byte value.
        for (name, id) in &methods {
            writeln!(d, "{}hm_{}: .asciz {}", p, id, asciz(name)).unwrap();
        }
        let mut types: Vec<(&String, &usize)> = self.type_ids.iter().collect();
        types.sort_by_key(|(_, id)| **id);
        for (name, id) in &types {
            writeln!(d, "{}htn_{}: .asciz {}", p, id, asciz(name)).unwrap();
        }
        d
    }

    /// `[name, kind, attribute count, conforms, id, vtable...]`
    fn type_descriptor(&self, d: &mut String, program: &Program, t: &TypeDef, p: &str) {
        let kind = if t.signature.is_some() {
            1
        } else if t.name == "String" {
            2
        } else if t.name.ends_with("[]") {
            3
        } else {
            0
        };

        // Methods without an implementation stay empty, and calling them is
        // an error of the dispatch.
        let mut vtable = vec!["0".to_string(); self.method_ids.len()];
        for (name, label) in &t.methods {
            let implemented = NATIVES.iter().any(|(native, _, _)| native == label)
                || program.functions.iter().any(|f| &f.name == label);
            if implemented {
                vtable[self.method_ids[name]] = format!("{}{}", p, mangle(label));
            }
        }
        let conforms: Vec<String> = t
            .conforms
            .iter()
            .map(|c| self.type_ids[c].to_string())
            .chain(std::iter::once("-1".to_string()))
            .collect();
        let display = t.signature.clone().unwrap_or_else(|| t.name.clone());
        let label = type_label(&t.name, p);

        writeln!(d, "        .p2align 3").unwrap();
        writeln!(d, "        .globl {}", label).unwrap();
        writeln!(d, "{}:", label).unwrap();
        writeln!(
            d,
            "        .quad {}_name, {}, {}, {}_conforms, {}",
            label,
            kind,
            t.attributes.len(),
            label,
            self.type_ids[&t.name]
        )
        .unwrap();
        writeln!(d, "        .quad {}", vtable.join(", ")).unwrap();
        writeln!(d, "{}_conforms: .quad {}", label, conforms.join(", ")).unwrap();
        writeln!(d, "{}_name: .asciz {}", label, asciz(&display)).unwrap();
    }
}

/// The symbol of the descriptor of a type: `ht_Number`.
pub fn type_label(name: &str, p: &str) -> String {
    format!("{}ht{}", p, &mangle(name)[1..])
}

/// A string for `.asciz`, with octal escapes for anything that is not
/// printable ASCII, which every assembler understands.
pub fn asciz(s: &str) -> String {
    let mut out = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(b as char),
            _ => write!(out, "\\{:03o}", b).unwrap(),
        }
    }
    out.push('"');
    out
}

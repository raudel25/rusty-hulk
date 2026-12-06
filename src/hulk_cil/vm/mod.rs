//! A virtual machine that executes CIL directly.

mod word;

use crate::hulk_ast::Span;
use crate::hulk_backend::{format_number, math, RuntimeError};
use crate::hulk_cil::ir::{natives, BinaryOp, Function, InstrKind, Program, TypeDef, UnaryOp, ENTRY};
use crate::hulk_semantic_check::builtins::{
    BOOLEAN_TYPE, EQUALS_FUNCTION, HASH_FUNCTION, NUMBER_TYPE, OBJECT_TYPE, STRING_TYPE,
    TO_STRING_FUNCTION,
};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;
use word::Word;

/// Maximum depth of nested calls before reporting a stack overflow.
const MAX_DEPTH: usize = 10_000;

pub fn run(program: &Program, out: &mut dyn Write) -> Result<(), RuntimeError> {
    let mut vm = Vm::new(program, out);
    vm.call(ENTRY, vec![], &Span::default())?;
    vm.out
        .flush()
        .map_err(|e| RuntimeError::new(format!("Cannot write the output: {}", e), Span::default()))
}

enum HeapObject {
    Object { type_id: usize, attributes: Vec<Word> },
    Str(String),
    Vector { type_id: usize, items: Vec<Word>, cursor: i64 },
}

/// A function with its locals and labels resolved to positions.
struct Loaded<'p> {
    function: &'p Function,
    slots: HashMap<&'p str, usize>,
    labels: HashMap<&'p str, usize>,
}

struct VmType<'p> {
    def: &'p TypeDef,
    attributes: HashMap<&'p str, usize>,
    methods: HashMap<&'p str, &'p str>,
    conforms: HashSet<&'p str>,
}

struct Vm<'p, 'o> {
    functions: HashMap<&'p str, Rc<Loaded<'p>>>,
    types: Vec<VmType<'p>>,
    type_ids: HashMap<&'p str, usize>,
    data: HashMap<&'p str, Word>,
    heap: Vec<HeapObject>,
    out: &'o mut dyn Write,
    depth: usize,
    seed: u64,
}

fn error<T>(message: String, span: &Span) -> Result<T, RuntimeError> {
    Err(RuntimeError::new(message, span.clone()))
}

fn null_error<T>(span: &Span) -> Result<T, RuntimeError> {
    error("Cannot use the value of a loop with no iterations".to_string(), span)
}

impl<'p, 'o> Vm<'p, 'o> {
    fn new(program: &'p Program, out: &'o mut dyn Write) -> Self {
        let functions = program
            .functions
            .iter()
            .map(|f| {
                let slots = f
                    .params
                    .iter()
                    .chain(&f.locals)
                    .enumerate()
                    .map(|(i, name)| (name.as_str(), i))
                    .collect();
                let labels = f
                    .body
                    .iter()
                    .enumerate()
                    .filter_map(|(i, instr)| match &instr.kind {
                        InstrKind::Label(label) => Some((label.as_str(), i)),
                        _ => None,
                    })
                    .collect();
                (f.name.as_str(), Rc::new(Loaded { function: f, slots, labels }))
            })
            .collect();

        let types: Vec<VmType> = program
            .types
            .iter()
            .map(|def| VmType {
                def,
                attributes: def
                    .attributes
                    .iter()
                    .enumerate()
                    .map(|(i, a)| (a.as_str(), i))
                    .collect(),
                methods: def
                    .methods
                    .iter()
                    .map(|(name, label)| (name.as_str(), label.as_str()))
                    .collect(),
                conforms: def.conforms.iter().map(String::as_str).collect(),
            })
            .collect();
        let type_ids = types
            .iter()
            .enumerate()
            .map(|(i, t)| (t.def.name.as_str(), i))
            .collect();

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            | 1;

        let mut vm = Vm {
            functions,
            types,
            type_ids,
            data: HashMap::new(),
            heap: vec![],
            out,
            depth: 0,
            seed,
        };
        for (label, value) in &program.data {
            let word = vm.alloc_string(value.clone());
            vm.data.insert(label, word);
        }
        vm
    }

    // Calls

    fn call(&mut self, label: &str, args: Vec<Word>, span: &Span) -> Result<Word, RuntimeError> {
        let Some(loaded) = self.functions.get(label).cloned() else {
            return self.native(label, args, span);
        };

        if self.depth >= MAX_DEPTH {
            return error("Stack overflow".to_string(), span);
        }
        self.depth += 1;
        let result = self.execute(&loaded, args);
        self.depth -= 1;
        result
    }

    fn execute(&mut self, loaded: &Loaded<'p>, args: Vec<Word>) -> Result<Word, RuntimeError> {
        let mut locals = vec![Word::NULL; loaded.slots.len()];
        for (slot, arg) in locals.iter_mut().zip(args) {
            *slot = arg;
        }

        let get = |locals: &Vec<Word>, name: &str| locals[loaded.slots[name]];
        let mut pending: Vec<Word> = vec![];
        let body = &loaded.function.body;
        let no_span = Span::default();
        let mut pc = 0;

        while pc < body.len() {
            let instr = &body[pc];
            let span = instr.span.as_ref().unwrap_or(&no_span);
            pc += 1;

            let (dst, value) = match &instr.kind {
                InstrKind::Assign { dst, src } => (dst, get(&locals, src)),
                InstrKind::Number { dst, value } => (dst, Word::number(*value)),
                InstrKind::Boolean { dst, value } => (dst, Word::boolean(*value)),
                InstrKind::Null { dst } => (dst, Word::NULL),
                InstrKind::Load { dst, label } => (dst, self.data[label.as_str()]),
                InstrKind::Binary { dst, op, lhs, rhs } => {
                    (dst, self.binary(*op, get(&locals, lhs), get(&locals, rhs), span)?)
                }
                InstrKind::Unary { dst, op, src } => {
                    let value = get(&locals, src);
                    let result = match op {
                        UnaryOp::Negate => Word::number(-self.number(value, span)?),
                        UnaryOp::Not => Word::boolean(!self.boolean(value, span)?),
                    };
                    (dst, result)
                }
                InstrKind::Same { dst, lhs, rhs } => {
                    (dst, Word::boolean(self.same(get(&locals, lhs), get(&locals, rhs))))
                }
                InstrKind::Label(_) => continue,
                InstrKind::Goto(label) => {
                    pc = loaded.labels[label.as_str()];
                    continue;
                }
                InstrKind::IfGoto { cond, label } => {
                    if self.boolean(get(&locals, cond), span)? {
                        pc = loaded.labels[label.as_str()];
                    }
                    continue;
                }
                InstrKind::Return(value) => return Ok(get(&locals, value)),
                InstrKind::Param(value) => {
                    pending.push(get(&locals, value));
                    continue;
                }
                InstrKind::Call { dst, function } => {
                    let args = std::mem::take(&mut pending);
                    (dst, self.call(function, args, span)?)
                }
                InstrKind::VCall { dst, method, .. } => {
                    let args = std::mem::take(&mut pending);
                    (dst, self.vcall(method, args, span)?)
                }
                InstrKind::Allocate { dst, type_name } => {
                    let type_id = self.type_id(type_name, span)?;
                    let size = self.types[type_id].def.attributes.len();
                    (dst, self.alloc(HeapObject::Object { type_id, attributes: vec![Word::NULL; size] }))
                }
                InstrKind::GetAttr { dst, object, attribute } => {
                    let (pointer, index) = self.attribute(get(&locals, object), attribute, span)?;
                    let HeapObject::Object { attributes, .. } = &self.heap[pointer] else { unreachable!() };
                    (dst, attributes[index])
                }
                InstrKind::SetAttr { object, attribute, value } => {
                    let (pointer, index) = self.attribute(get(&locals, object), attribute, span)?;
                    let value = get(&locals, value);
                    let HeapObject::Object { attributes, .. } = &mut self.heap[pointer] else { unreachable!() };
                    attributes[index] = value;
                    continue;
                }
                InstrKind::Array { dst, type_name, size } => {
                    let type_id = self.type_id(type_name, span)?;
                    let size = self.number(get(&locals, size), span)? as usize;
                    (dst, self.alloc(HeapObject::Vector { type_id, items: vec![Word::NULL; size], cursor: -1 }))
                }
                InstrKind::GetIndex { dst, vector, index } => {
                    (dst, self.get_index(get(&locals, vector), get(&locals, index), span)?)
                }
                InstrKind::SetIndex { vector, index, value } => {
                    let (pointer, i) = self.index(get(&locals, vector), get(&locals, index), span)?;
                    let value = get(&locals, value);
                    let HeapObject::Vector { items, .. } = &mut self.heap[pointer] else { unreachable!() };
                    items[i] = value;
                    continue;
                }
                InstrKind::Length { dst, vector } => {
                    let items = self.vector_items(get(&locals, vector), span)?;
                    (dst, Word::number(items.len() as f64))
                }
                InstrKind::IsType { dst, value, type_name } => {
                    (dst, Word::boolean(self.conforms(get(&locals, value), type_name)))
                }
                InstrKind::Cast { dst, value, type_name } => {
                    let value = get(&locals, value);
                    if !self.conforms(value, type_name) {
                        return error(
                            format!("Cannot cast {} to {}", self.type_name(value), type_name),
                            span,
                        );
                    }
                    (dst, value)
                }
                InstrKind::Print(value) => {
                    let text = self.to_string(get(&locals, value), span)?;
                    writeln!(self.out, "{}", text).map_err(|e| {
                        RuntimeError::new(format!("Cannot write the output: {}", e), span.clone())
                    })?;
                    continue;
                }
            };

            locals[loaded.slots[dst.as_str()]] = value;
        }

        Ok(Word::NULL)
    }

    /// Calls `method` on the first argument, by its dynamic type.
    fn vcall(&mut self, method: &str, args: Vec<Word>, span: &Span) -> Result<Word, RuntimeError> {
        let receiver = args[0];
        // null only has the methods of Object.
        let object_method = [TO_STRING_FUNCTION, EQUALS_FUNCTION, HASH_FUNCTION].contains(&method);
        if receiver.is_null() && !object_method {
            return null_error(span);
        }

        let t = &self.types[self.dynamic_type(receiver)];
        match t.methods.get(method) {
            Some(label) => {
                let label: &'p str = label;
                self.call(label, args, span)
            }
            None => error(
                format!("Method {} is not defined in {}", method, self.type_name(receiver)),
                span,
            ),
        }
    }

    // Values

    fn alloc(&mut self, object: HeapObject) -> Word {
        self.heap.push(object);
        Word::pointer(self.heap.len() - 1)
    }

    fn alloc_string(&mut self, s: String) -> Word {
        self.alloc(HeapObject::Str(s))
    }

    fn type_id(&self, name: &str, span: &Span) -> Result<usize, RuntimeError> {
        match self.type_ids.get(name) {
            Some(id) => Ok(*id),
            None => error(format!("Type {} is not defined", name), span),
        }
    }

    /// The type that answers the methods and type tests of a word.
    fn dynamic_type(&self, word: Word) -> usize {
        let name = if word.as_number().is_some() {
            NUMBER_TYPE
        } else if word.as_boolean().is_some() {
            BOOLEAN_TYPE
        } else {
            match word.as_pointer().map(|p| &self.heap[p]) {
                Some(HeapObject::Object { type_id, .. }) => return *type_id,
                Some(HeapObject::Vector { type_id, .. }) => return *type_id,
                Some(HeapObject::Str(_)) => STRING_TYPE,
                None => OBJECT_TYPE,
            }
        };
        self.type_ids[name]
    }

    /// The name of the dynamic type of a word, for error messages. Functions
    /// are named by their signature.
    fn type_name(&self, word: Word) -> String {
        if word.is_null() {
            return "Null".to_string();
        }
        let def = self.types[self.dynamic_type(word)].def;
        def.signature.clone().unwrap_or_else(|| def.name.clone())
    }

    fn conforms(&self, word: Word, target: &str) -> bool {
        if word.is_null() {
            return false;
        }
        if target == OBJECT_TYPE {
            return true;
        }
        let t = &self.types[self.dynamic_type(word)];
        t.def.name == target || t.conforms.contains(target)
    }

    fn number(&self, word: Word, span: &Span) -> Result<f64, RuntimeError> {
        match word.as_number() {
            Some(n) => Ok(n),
            None if word.is_null() => null_error(span),
            None => error(format!("Expected Number, got {}", self.type_name(word)), span),
        }
    }

    fn boolean(&self, word: Word, span: &Span) -> Result<bool, RuntimeError> {
        match word.as_boolean() {
            Some(b) => Ok(b),
            None if word.is_null() => null_error(span),
            None => error(format!("Expected Boolean, got {}", self.type_name(word)), span),
        }
    }

    fn string(&self, word: Word) -> Option<&String> {
        match word.as_pointer().map(|p| &self.heap[p]) {
            Some(HeapObject::Str(s)) => Some(s),
            _ => None,
        }
    }

    /// Identity of references, equality of numbers, booleans and strings.
    fn same(&self, a: Word, b: Word) -> bool {
        match (a.as_number(), b.as_number(), self.string(a), self.string(b)) {
            (Some(x), Some(y), _, _) => x == y,
            (_, _, Some(x), Some(y)) => x == y,
            _ => a == b,
        }
    }

    fn binary(&self, op: BinaryOp, a: Word, b: Word, span: &Span) -> Result<Word, RuntimeError> {
        if let BinaryOp::Equal | BinaryOp::NotEqual = op {
            return Ok(Word::boolean(self.same(a, b) == (op == BinaryOp::Equal)));
        }

        let x = self.number(a, span)?;
        let y = self.number(b, span)?;

        Ok(match op {
            BinaryOp::Add => Word::number(x + y),
            BinaryOp::Subtract => Word::number(x - y),
            BinaryOp::Multiply => Word::number(x * y),
            BinaryOp::Divide => Word::number(x / y),
            BinaryOp::Power => Word::number(math::pow(x, y)),
            BinaryOp::Modulus => Word::number(math::modulus(x, y)),
            BinaryOp::Less => Word::boolean(x < y),
            BinaryOp::LessEqual => Word::boolean(x <= y),
            BinaryOp::Greater => Word::boolean(x > y),
            BinaryOp::GreaterEqual => Word::boolean(x >= y),
            BinaryOp::Equal | BinaryOp::NotEqual => unreachable!(),
        })
    }

    /// The text of a word, using the `toString()` of objects.
    fn to_string(&mut self, word: Word, span: &Span) -> Result<String, RuntimeError> {
        if let Some(n) = word.as_number() {
            return Ok(format_number(n));
        }
        if let Some(b) = word.as_boolean() {
            return Ok(b.to_string());
        }
        let Some(pointer) = word.as_pointer() else {
            return Ok("null".to_string());
        };

        match &self.heap[pointer] {
            HeapObject::Str(s) => Ok(s.clone()),
            HeapObject::Vector { items, .. } => {
                let items = items.clone();
                let mut parts = vec![];
                for item in items {
                    parts.push(self.to_string(item, span)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            HeapObject::Object { .. } => {
                let text = self.vcall(TO_STRING_FUNCTION, vec![word], span)?;
                self.to_string(text, span)
            }
        }
    }

    fn attribute(&self, object: Word, attribute: &str, span: &Span) -> Result<(usize, usize), RuntimeError> {
        if let Some(pointer) = object.as_pointer() {
            if let HeapObject::Object { type_id, .. } = &self.heap[pointer] {
                if let Some(index) = self.types[*type_id].attributes.get(attribute) {
                    return Ok((pointer, *index));
                }
            }
        }
        if object.is_null() {
            return null_error(span);
        }
        error(
            format!("Attribute {} is not defined in {}", attribute, self.type_name(object)),
            span,
        )
    }

    // Vectors

    fn vector_items(&self, vector: Word, span: &Span) -> Result<&Vec<Word>, RuntimeError> {
        match vector.as_pointer().map(|p| &self.heap[p]) {
            Some(HeapObject::Vector { items, .. }) => Ok(items),
            _ if vector.is_null() => null_error(span),
            _ => error(format!("Cannot index {}", self.type_name(vector)), span),
        }
    }

    /// The vector and the position of a valid index.
    fn index(&self, vector: Word, index: Word, span: &Span) -> Result<(usize, usize), RuntimeError> {
        let size = self.vector_items(vector, span)?.len();
        let n = self.number(index, span)?;

        if n.fract() != 0.0 {
            return error(format!("Index must be an integer, got {}", format_number(n)), span);
        }
        if n < 0.0 || n >= size as f64 {
            return error(
                format!("Index {} out of range for vector of size {}", format_number(n), size),
                span,
            );
        }

        Ok((vector.as_pointer().unwrap(), n as usize))
    }

    fn get_index(&self, vector: Word, index: Word, span: &Span) -> Result<Word, RuntimeError> {
        let (pointer, i) = self.index(vector, index, span)?;
        let HeapObject::Vector { items, .. } = &self.heap[pointer] else { unreachable!() };
        Ok(items[i])
    }

    // Runtime

    fn native(&mut self, label: &str, args: Vec<Word>, span: &Span) -> Result<Word, RuntimeError> {
        let number_arg = |vm: &Self, i: usize| vm.number(args[i], span);

        Ok(match label {
            natives::OBJECT_TO_STRING => {
                let word = args[0];
                let text = match word.as_pointer().map(|p| &self.heap[p]) {
                    Some(HeapObject::Object { type_id, .. }) => {
                        let def = self.types[*type_id].def;
                        match def.signature {
                            Some(_) => "<function>".to_string(),
                            None => def.name.clone(),
                        }
                    }
                    _ => self.to_string(word, span)?,
                };
                self.alloc_string(text)
            }
            natives::OBJECT_HASH => Word::number(self.hash(args[0])),
            natives::OBJECT_EQUALS => Word::boolean(self.same(args[0], args[1])),
            natives::VECTOR_SIZE => Word::number(self.vector_items(args[0], span)?.len() as f64),
            natives::VECTOR_NEXT => {
                let size = self.vector_items(args[0], span)?.len() as i64;
                let HeapObject::Vector { cursor, .. } = &mut self.heap[args[0].as_pointer().unwrap()] else {
                    unreachable!()
                };
                *cursor = (*cursor + 1).min(size);
                Word::boolean(*cursor < size)
            }
            natives::VECTOR_CURRENT => {
                let HeapObject::Vector { cursor, .. } = &self.heap[args[0].as_pointer().unwrap()] else {
                    unreachable!()
                };
                let cursor = Word::number(*cursor as f64);
                self.get_index(args[0], cursor, span)?
            }
            natives::VECTOR_GET_INDEX => self.get_index(args[0], args[1], span)?,
            natives::SQRT => Word::number(number_arg(self, 0)?.sqrt()),
            natives::SIN => Word::number(math::sin(number_arg(self, 0)?)),
            natives::COS => Word::number(math::cos(number_arg(self, 0)?)),
            natives::EXP => Word::number(math::exp(number_arg(self, 0)?)),
            natives::LOG => {
                let base = number_arg(self, 0)?;
                let x = number_arg(self, 1)?;
                Word::number(math::log(base, x))
            }
            natives::RAND => Word::number(self.next_random()),
            natives::CONCAT | natives::CONCAT_SPACE => {
                let left = self.to_string(args[0], span)?;
                let right = self.to_string(args[1], span)?;
                let separator = if label == natives::CONCAT_SPACE { " " } else { "" };
                self.alloc_string(format!("{}{}{}", left, separator, right))
            }
            natives::IS_VECTOR => Word::boolean(matches!(
                args[0].as_pointer().map(|p| &self.heap[p]),
                Some(HeapObject::Vector { .. })
            )),
            natives::PUSH => {
                let HeapObject::Vector { items, .. } = &mut self.heap[args[0].as_pointer().unwrap()] else {
                    unreachable!()
                };
                items.push(args[1]);
                Word::NULL
            }
            _ => return error(format!("Function {} is not defined", label), span),
        })
    }

    /// Numbers hash to themselves, strings with FNV-1a and references by
    /// identity.
    fn hash(&self, word: Word) -> f64 {
        if let Some(n) = word.as_number() {
            return n;
        }
        if let Some(b) = word.as_boolean() {
            return b as u8 as f64;
        }
        if let Some(s) = self.string(word) {
            let mut h: u32 = 0x811c9dc5;
            for byte in s.bytes() {
                h ^= byte as u32;
                h = h.wrapping_mul(0x01000193);
            }
            return h as f64;
        }
        word.as_pointer().map_or(0.0, |p| p as f64)
    }

    /// A number in [0, 1), with xorshift64.
    fn next_random(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }
}

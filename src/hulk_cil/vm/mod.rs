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

/// The minimum number of allocations between two collections.
const GC_MIN_THRESHOLD: usize = 10_000;

/// Runs a program. With `gc_stress`, the garbage collector runs at every
/// safepoint after an allocation, to find values it does not see as roots.
pub fn run(program: &Program, out: &mut dyn Write, gc_stress: bool) -> Result<(), RuntimeError> {
    let mut vm = Vm::new(program, out, gc_stress);
    vm.call(vm.callee(ENTRY), vec![], &Span::default())?;
    vm.out
        .flush()
        .map_err(|e| RuntimeError::new(format!("Cannot write the output: {}", e), Span::default()))
}

enum HeapObject {
    Object { type_id: usize, attributes: Vec<Word> },
    Str(String),
    Vector { type_id: usize, items: Vec<Word>, cursor: i64 },
    /// A slot freed by the garbage collector, to be reused.
    Free,
}

/// The values of a call in progress: the roots of the garbage collector.
struct Frame {
    locals: Vec<Word>,
    /// Arguments pushed with PARAM for the next call.
    pending: Vec<Word>,
}

/// A function compiled for the machine: locals, labels, functions, methods,
/// attributes and types resolved to positions when the program is loaded, so
/// running it does no lookups by name.
struct Loaded<'p> {
    function: &'p Function,
    slots: usize,
    code: Vec<Op<'p>>,
}

#[derive(Clone, Copy)]
enum Callee<'p> {
    Function(usize),
    Native(&'p str),
}

/// An instruction with its operands as slots of the frame.
enum Op<'p> {
    Assign(usize, usize),
    Const(usize, Word),
    Binary(usize, BinaryOp, usize, usize),
    Unary(usize, UnaryOp, usize),
    Same(usize, usize, usize),
    Nop,
    Goto(usize),
    IfGoto(usize, usize),
    Return(usize),
    Param(usize),
    Call(usize, Callee<'p>),
    /// The method id, an index into the method tables of the types.
    VCall(usize, usize),
    /// The type id, or the name of a type that does not exist.
    Allocate(usize, Result<usize, &'p str>),
    /// The position of the attribute: the same in every type that has it.
    GetAttr(usize, usize, Result<usize, &'p str>),
    SetAttr(usize, Result<usize, &'p str>, usize),
    Array(usize, Result<usize, &'p str>, usize),
    GetIndex(usize, usize, usize),
    SetIndex(usize, usize, usize),
    Length(usize, usize),
    IsType(usize, usize, &'p str),
    Cast(usize, usize, &'p str),
    Print(usize),
}

struct VmType<'p> {
    def: &'p TypeDef,
    /// Indexed by method id.
    methods: Vec<Option<Callee<'p>>>,
    conforms: HashSet<&'p str>,
}

struct Vm<'p, 'o> {
    functions: Vec<Rc<Loaded<'p>>>,
    types: Vec<VmType<'p>>,
    type_ids: HashMap<&'p str, usize>,
    method_ids: HashMap<&'p str, usize>,
    method_names: Vec<&'p str>,
    /// The string literals, which are roots.
    data: Vec<Word>,
    heap: Vec<HeapObject>,
    /// Slots of the heap freed by the garbage collector.
    free: Vec<usize>,
    /// The calls in progress, innermost last.
    frames: Vec<Frame>,
    /// Allocations since the last collection, and how many trigger the next.
    allocations: usize,
    threshold: usize,
    /// Set when the next safepoint must collect.
    gc_pending: bool,
    gc_stress: bool,
    out: &'o mut dyn Write,
    depth: usize,
    seed: u64,
}

fn error<T>(message: String, span: &Span) -> Result<T, RuntimeError> {
    Err(RuntimeError::new(message, span.clone()))
}

/// A pointer to a freed slot means that the garbage collector missed a root.
fn freed(word: Word) -> ! {
    panic!("use of an object freed by the garbage collector: {:?}", word)
}

fn null_error<T>(span: &Span) -> Result<T, RuntimeError> {
    error("Cannot use the value of a loop with no iterations".to_string(), span)
}

impl<'p, 'o> Vm<'p, 'o> {
    fn new(program: &'p Program, out: &'o mut dyn Write, gc_stress: bool) -> Self {
        let function_ids: HashMap<&str, usize> = program
            .functions
            .iter()
            .enumerate()
            .map(|(i, f)| (f.name.as_str(), i))
            .collect();
        let callee = |label: &'p str| match function_ids.get(label) {
            Some(i) => Callee::Function(*i),
            None => Callee::Native(label),
        };

        // Every method name gets an id, for the method tables.
        let mut method_names: Vec<&str> = vec![];
        let add_method = |name: &'p str, names: &mut Vec<&'p str>| {
            if !names.contains(&name) {
                names.push(name);
            }
        };
        for name in [TO_STRING_FUNCTION, EQUALS_FUNCTION, HASH_FUNCTION] {
            add_method(name, &mut method_names);
        }
        for t in &program.types {
            for (name, _) in &t.methods {
                add_method(name, &mut method_names);
            }
        }
        for f in &program.functions {
            for instr in &f.body {
                if let InstrKind::VCall { method, .. } = &instr.kind {
                    add_method(method, &mut method_names);
                }
            }
        }
        let method_ids: HashMap<&str, usize> =
            method_names.iter().enumerate().map(|(i, n)| (*n, i)).collect();

        let types: Vec<VmType> = program
            .types
            .iter()
            .map(|def| {
                let mut methods = vec![None; method_names.len()];
                for (name, label) in &def.methods {
                    methods[method_ids[name.as_str()]] = Some(callee(label));
                }
                VmType {
                    def,
                    methods,
                    conforms: def.conforms.iter().map(String::as_str).collect(),
                }
            })
            .collect();
        let type_ids: HashMap<&str, usize> = types
            .iter()
            .enumerate()
            .map(|(i, t)| (t.def.name.as_str(), i))
            .collect();

        // An attribute has the same position in every type that has it, since
        // inherited attributes come first.
        let mut attributes: HashMap<&str, usize> = HashMap::new();
        for t in &program.types {
            for (i, attribute) in t.attributes.iter().enumerate() {
                attributes.insert(attribute, i);
            }
        }

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            | 1;

        let mut vm = Vm {
            functions: vec![],
            types,
            type_ids,
            method_ids,
            method_names,
            data: vec![],
            heap: vec![],
            free: vec![],
            frames: vec![],
            allocations: 0,
            threshold: GC_MIN_THRESHOLD,
            gc_pending: false,
            gc_stress,
            out,
            depth: 0,
            seed,
        };

        let mut data: HashMap<&str, Word> = HashMap::new();
        for (label, value) in &program.data {
            let word = vm.alloc_string(value.clone());
            data.insert(label, word);
            vm.data.push(word);
        }

        let type_id = |name: &'p str| vm.type_ids.get(name).copied().ok_or(name);
        let attribute = |name: &'p str| attributes.get(name).copied().ok_or(name);
        let functions = program
            .functions
            .iter()
            .map(|f| {
                let slots: HashMap<&str, usize> = f
                    .params
                    .iter()
                    .chain(&f.locals)
                    .enumerate()
                    .map(|(i, name)| (name.as_str(), i))
                    .collect();
                let labels: HashMap<&str, usize> = f
                    .body
                    .iter()
                    .enumerate()
                    .filter_map(|(i, instr)| match &instr.kind {
                        InstrKind::Label(label) => Some((label.as_str(), i)),
                        _ => None,
                    })
                    .collect();
                let slot = |name: &String| slots[name.as_str()];

                let code = f
                    .body
                    .iter()
                    .map(|instr| match &instr.kind {
                        InstrKind::Assign { dst, src } => Op::Assign(slot(dst), slot(src)),
                        InstrKind::Number { dst, value } => Op::Const(slot(dst), Word::number(*value)),
                        InstrKind::Boolean { dst, value } => Op::Const(slot(dst), Word::boolean(*value)),
                        InstrKind::Null { dst } => Op::Const(slot(dst), Word::NULL),
                        InstrKind::Load { dst, label } => Op::Const(slot(dst), data[label.as_str()]),
                        InstrKind::Binary { dst, op, lhs, rhs } => {
                            Op::Binary(slot(dst), *op, slot(lhs), slot(rhs))
                        }
                        InstrKind::Unary { dst, op, src } => Op::Unary(slot(dst), *op, slot(src)),
                        InstrKind::Same { dst, lhs, rhs } => Op::Same(slot(dst), slot(lhs), slot(rhs)),
                        InstrKind::Label(_) => Op::Nop,
                        InstrKind::Goto(label) => Op::Goto(labels[label.as_str()]),
                        InstrKind::IfGoto { cond, label } => Op::IfGoto(slot(cond), labels[label.as_str()]),
                        InstrKind::Return(value) => Op::Return(slot(value)),
                        InstrKind::Param(value) => Op::Param(slot(value)),
                        InstrKind::Call { dst, function } => Op::Call(slot(dst), callee(function)),
                        InstrKind::VCall { dst, method, .. } => {
                            Op::VCall(slot(dst), vm.method_ids[method.as_str()])
                        }
                        InstrKind::Allocate { dst, type_name } => Op::Allocate(slot(dst), type_id(type_name)),
                        InstrKind::GetAttr { dst, object, attribute: a } => {
                            Op::GetAttr(slot(dst), slot(object), attribute(a))
                        }
                        InstrKind::SetAttr { object, attribute: a, value } => {
                            Op::SetAttr(slot(object), attribute(a), slot(value))
                        }
                        InstrKind::Array { dst, type_name, size } => {
                            Op::Array(slot(dst), type_id(type_name), slot(size))
                        }
                        InstrKind::GetIndex { dst, vector, index } => {
                            Op::GetIndex(slot(dst), slot(vector), slot(index))
                        }
                        InstrKind::SetIndex { vector, index, value } => {
                            Op::SetIndex(slot(vector), slot(index), slot(value))
                        }
                        InstrKind::Length { dst, vector } => Op::Length(slot(dst), slot(vector)),
                        InstrKind::IsType { dst, value, type_name } => {
                            Op::IsType(slot(dst), slot(value), type_name)
                        }
                        InstrKind::Cast { dst, value, type_name } => Op::Cast(slot(dst), slot(value), type_name),
                        InstrKind::Print(value) => Op::Print(slot(value)),
                    })
                    .collect();

                Rc::new(Loaded { function: f, slots: slots.len(), code })
            })
            .collect();
        vm.functions = functions;
        vm
    }

    // Calls

    fn call(&mut self, callee: Callee<'p>, args: Vec<Word>, span: &Span) -> Result<Word, RuntimeError> {
        let loaded = match callee {
            Callee::Function(i) => self.functions[i].clone(),
            Callee::Native(label) => {
                // The arguments of a native are roots while it runs: it may
                // call back into CIL code, like toString().
                self.frames.push(Frame { locals: args.clone(), pending: vec![] });
                let result = self.native(label, args, span);
                self.frames.pop();
                return result;
            }
        };

        if self.depth >= MAX_DEPTH {
            return error("Stack overflow".to_string(), span);
        }
        self.depth += 1;
        let result = self.execute(&loaded, args);
        self.depth -= 1;
        result
    }

    fn execute(&mut self, loaded: &Loaded<'p>, mut args: Vec<Word>) -> Result<Word, RuntimeError> {
        args.resize(loaded.slots, Word::NULL);
        self.frames.push(Frame { locals: args, pending: vec![] });
        let result = self.run_body(loaded);
        self.frames.pop();
        result
    }

    /// The function or native with this label.
    fn callee(&self, label: &'p str) -> Callee<'p> {
        match self.functions.iter().position(|f| f.function.name == label) {
            Some(i) => Callee::Function(i),
            None => Callee::Native(label),
        }
    }

    fn frame(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap()
    }

    fn get(&self, slot: usize) -> Word {
        self.frames.last().unwrap().locals[slot]
    }

    fn run_body(&mut self, loaded: &Loaded<'p>) -> Result<Word, RuntimeError> {
        let body = &loaded.function.body;
        let no_span = Span::default();
        let mut pc = 0;

        while pc < loaded.code.len() {
            // A safepoint: between two instructions every live value is in
            // a frame.
            if self.gc_pending {
                self.collect();
            }

            let span = body[pc].span.as_ref().unwrap_or(&no_span);
            let op = &loaded.code[pc];
            pc += 1;

            let (dst, value) = match *op {
                Op::Assign(dst, src) => (dst, self.get(src)),
                Op::Const(dst, word) => (dst, word),
                Op::Binary(dst, op, lhs, rhs) => (dst, self.binary(op, self.get(lhs), self.get(rhs), span)?),
                Op::Unary(dst, op, src) => {
                    let value = self.get(src);
                    let result = match op {
                        UnaryOp::Negate => Word::number(-self.number(value, span)?),
                        UnaryOp::Not => Word::boolean(!self.boolean(value, span)?),
                    };
                    (dst, result)
                }
                Op::Same(dst, lhs, rhs) => (dst, Word::boolean(self.same(self.get(lhs), self.get(rhs)))),
                Op::Nop => continue,
                Op::Goto(target) => {
                    pc = target;
                    continue;
                }
                Op::IfGoto(cond, target) => {
                    if self.boolean(self.get(cond), span)? {
                        pc = target;
                    }
                    continue;
                }
                Op::Return(value) => return Ok(self.get(value)),
                Op::Param(value) => {
                    let value = self.get(value);
                    self.frame().pending.push(value);
                    continue;
                }
                Op::Call(dst, callee) => {
                    let args = std::mem::take(&mut self.frame().pending);
                    (dst, self.call(callee, args, span)?)
                }
                Op::VCall(dst, method) => {
                    let args = std::mem::take(&mut self.frame().pending);
                    (dst, self.vcall(method, args, span)?)
                }
                Op::Allocate(dst, type_id) => {
                    let type_id = self.type_id(type_id, span)?;
                    let size = self.types[type_id].def.attributes.len();
                    (dst, self.alloc(HeapObject::Object { type_id, attributes: vec![Word::NULL; size] }))
                }
                Op::GetAttr(dst, object, attribute) => {
                    let (pointer, index) = self.attribute(self.get(object), attribute, span)?;
                    let HeapObject::Object { attributes, .. } = &self.heap[pointer] else { unreachable!() };
                    (dst, attributes[index])
                }
                Op::SetAttr(object, attribute, value) => {
                    let (pointer, index) = self.attribute(self.get(object), attribute, span)?;
                    let value = self.get(value);
                    let HeapObject::Object { attributes, .. } = &mut self.heap[pointer] else { unreachable!() };
                    attributes[index] = value;
                    continue;
                }
                Op::Array(dst, type_id, size) => {
                    let type_id = self.type_id(type_id, span)?;
                    let size = self.number(self.get(size), span)? as usize;
                    (dst, self.alloc(HeapObject::Vector { type_id, items: vec![Word::NULL; size], cursor: -1 }))
                }
                Op::GetIndex(dst, vector, index) => (dst, self.get_index(self.get(vector), self.get(index), span)?),
                Op::SetIndex(vector, index, value) => {
                    let (pointer, i) = self.index(self.get(vector), self.get(index), span)?;
                    let value = self.get(value);
                    let HeapObject::Vector { items, .. } = &mut self.heap[pointer] else { unreachable!() };
                    items[i] = value;
                    continue;
                }
                Op::Length(dst, vector) => {
                    let items = self.vector_items(self.get(vector), span)?;
                    (dst, Word::number(items.len() as f64))
                }
                Op::IsType(dst, value, type_name) => (dst, Word::boolean(self.conforms(self.get(value), type_name))),
                Op::Cast(dst, value, type_name) => {
                    let value = self.get(value);
                    if !self.conforms(value, type_name) {
                        return error(
                            format!("Cannot cast {} to {}", self.type_name(value), type_name),
                            span,
                        );
                    }
                    (dst, value)
                }
                Op::Print(value) => {
                    let text = self.to_string(self.get(value), span)?;
                    writeln!(self.out, "{}", text).map_err(|e| {
                        RuntimeError::new(format!("Cannot write the output: {}", e), span.clone())
                    })?;
                    continue;
                }
            };

            self.frame().locals[dst] = value;
        }

        Ok(Word::NULL)
    }

    /// Calls the method with id `method` on the first argument, by its
    /// dynamic type.
    fn vcall(&mut self, method: usize, args: Vec<Word>, span: &Span) -> Result<Word, RuntimeError> {
        let receiver = args[0];
        // null only has the methods of Object, whose ids are 0 to 2.
        if receiver.is_null() && method > 2 {
            return null_error(span);
        }

        match self.types[self.dynamic_type(receiver)].methods[method] {
            Some(callee) => self.call(callee, args, span),
            None => error(
                format!(
                    "Method {} is not defined in {}",
                    self.method_names[method],
                    self.type_name(receiver)
                ),
                span,
            ),
        }
    }

    // Values

    fn alloc(&mut self, object: HeapObject) -> Word {
        self.allocations += 1;
        if self.allocations >= self.threshold || self.gc_stress {
            self.gc_pending = true;
        }

        match self.free.pop() {
            Some(slot) => {
                self.heap[slot] = object;
                Word::pointer(slot)
            }
            None => {
                self.heap.push(object);
                Word::pointer(self.heap.len() - 1)
            }
        }
    }

    // Garbage collection

    /// Mark and sweep: everything reachable from the frames and the string
    /// literals is kept; the rest becomes free slots.
    fn collect(&mut self) {
        let mut marked = vec![false; self.heap.len()];
        let mut pending: Vec<usize> = self
            .frames
            .iter()
            .flat_map(|f| f.locals.iter().chain(&f.pending))
            .chain(&self.data)
            .filter_map(|w| w.as_pointer())
            .collect();

        while let Some(pointer) = pending.pop() {
            if marked[pointer] {
                continue;
            }
            marked[pointer] = true;
            let children = match &self.heap[pointer] {
                HeapObject::Object { attributes, .. } => attributes,
                HeapObject::Vector { items, .. } => items,
                HeapObject::Str(_) | HeapObject::Free => continue,
            };
            pending.extend(children.iter().filter_map(|w| w.as_pointer()));
        }

        self.free.clear();
        for (slot, object) in self.heap.iter_mut().enumerate() {
            if !marked[slot] {
                *object = HeapObject::Free;
                self.free.push(slot);
            }
        }

        let live = self.heap.len() - self.free.len();
        self.threshold = live.max(GC_MIN_THRESHOLD);
        self.allocations = 0;
        self.gc_pending = false;
    }

    fn alloc_string(&mut self, s: String) -> Word {
        self.alloc(HeapObject::Str(s))
    }

    fn type_id(&self, type_id: Result<usize, &str>, span: &Span) -> Result<usize, RuntimeError> {
        match type_id {
            Ok(id) => Ok(id),
            Err(name) => error(format!("Type {} is not defined", name), span),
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
                Some(HeapObject::Free) => freed(word),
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
                let to_string = self.method_ids[TO_STRING_FUNCTION];
                let text = self.vcall(to_string, vec![word], span)?;
                self.to_string(text, span)
            }
            HeapObject::Free => freed(word),
        }
    }

    /// The object and the position of one of its attributes.
    fn attribute(
        &self,
        object: Word,
        attribute: Result<usize, &str>,
        span: &Span,
    ) -> Result<(usize, usize), RuntimeError> {
        if let (Some(pointer), Ok(index)) = (object.as_pointer(), attribute) {
            if let HeapObject::Object { attributes, .. } = &self.heap[pointer] {
                if index < attributes.len() {
                    return Ok((pointer, index));
                }
            }
        }
        if object.is_null() {
            return null_error(span);
        }
        error(
            format!("Attribute {:?} is not defined in {}", attribute, self.type_name(object)),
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
            natives::STRING_SIZE => {
                let size = self.string(args[0]).map_or(0, |s| s.chars().count());
                Word::number(size as f64)
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hulk_cil::lower;
    use crate::{hulk_parser, hulk_semantic_check};

    /// The output of a program and the size of the heap when it ends.
    fn run_and_measure(code: &str) -> (String, usize) {
        let program = hulk_parser::parse_input(code).expect("parser errors");
        let checked = hulk_semantic_check::check(&program).expect("semantic errors");
        let cil = lower(&checked);

        let mut out = vec![];
        let mut vm = Vm::new(&cil, &mut out, false);
        vm.call(vm.callee(ENTRY), vec![], &Span::default()).expect("runtime error");
        let size = vm.heap.len();
        drop(vm);

        (String::from_utf8(out).unwrap(), size)
    }

    #[test]
    fn garbage_is_collected() {
        // Every iteration allocates an object and two strings.
        let code = "
            type Box(v: Number) { v = v; get(): Number => self.v; }
            let total = 0, i = 0 in {
                while (i < 200000) {
                    let b = new Box(i), s = \"x\" @ i in total := total + b.get();
                    i := i + 1;
                };
                print(total);
            };
        ";

        let (out, size) = run_and_measure(code);

        assert_eq!(out, "19999900000\n");
        assert!(size < 50_000, "the heap has {} slots", size);
    }
}

use crate::hulk_ast::{DecFunc, DecProtocol, DecType, DecVar, Expr, Node};
use crate::hulk_semantic_check::builtins::{
    CURRENT_FUNCTION, GET_INDEX_FUNCTION, INDEXABLE_PROTOCOL, ITERABLE_PROTOCOL, NEXT_FUNCTION,
    OBJECT_TYPE, SET_INDEX_FUNCTION,
};
use std::collections::HashMap;

pub struct FunctionInfo<'a> {
    pub args: Vec<&'a str>,
    pub body: &'a Expr,
}

pub struct MethodInfo<'a> {
    /// The type that declares the method.
    pub owner: &'a str,
    pub name: &'a str,
    pub args: Vec<&'a str>,
    pub body: &'a Expr,
}

pub struct TypeInfo<'a> {
    /// None when the parent is `Object`.
    pub parent: Option<&'a str>,
    pub args: Vec<&'a str>,
    pub parent_args: &'a [Expr],
    pub properties: Vec<(&'a str, &'a Expr)>,
    pub methods: HashMap<&'a str, MethodInfo<'a>>,
}

impl<'a> TypeInfo<'a> {
    /// A type without arguments that passes none to its parent takes its
    /// parent's arguments.
    pub fn inherits_args(&self) -> bool {
        self.parent.is_some() && self.args.is_empty() && self.parent_args.is_empty()
    }
}

pub struct ProtocolInfo<'a> {
    pub parent: Option<&'a str>,
    /// Name and number of arguments of each method.
    pub methods: Vec<(&'a str, usize)>,
}

/// The declarations of a program, as the interpreter needs them.
#[derive(Default)]
pub struct RuntimeTypes<'a> {
    pub functions: HashMap<&'a str, FunctionInfo<'a>>,
    pub types: HashMap<&'a str, TypeInfo<'a>>,
    pub protocols: HashMap<&'a str, ProtocolInfo<'a>>,
}

pub fn dec_var_name<'a>(d: &'a DecVar) -> &'a str {
    match d {
        DecVar::WithType { name, .. } | DecVar::NoType { name, .. } => name,
        DecVar::Error => "",
    }
}

fn dec_func_parts<'a>(d: &'a DecFunc) -> (&'a str, Vec<&'a str>) {
    match d {
        DecFunc::WithType { name, args, .. } | DecFunc::NoType { name, args, .. } => {
            (name, args.iter().map(dec_var_name).collect())
        }
        DecFunc::Error => ("", vec![]),
    }
}

impl<'a> RuntimeTypes<'a> {
    pub fn new() -> Self {
        let mut runtime_types = Self::default();

        runtime_types.protocols.insert(
            ITERABLE_PROTOCOL,
            ProtocolInfo {
                parent: None,
                methods: vec![(NEXT_FUNCTION, 0), (CURRENT_FUNCTION, 0)],
            },
        );
        runtime_types.protocols.insert(
            INDEXABLE_PROTOCOL,
            ProtocolInfo {
                parent: None,
                methods: vec![(GET_INDEX_FUNCTION, 1), (SET_INDEX_FUNCTION, 1)],
            },
        );

        runtime_types
    }

    /// Registers the declarations of `program`; its main expression is ignored.
    pub fn collect(&mut self, program: &'a Vec<Node>) {
        for node in program {
            match node {
                Node::Function { d, body, .. } => {
                    let (name, args) = dec_func_parts(d);
                    self.functions.insert(name, FunctionInfo { args, body });
                }
                Node::Type {
                    d,
                    properties,
                    functions,
                    ..
                } => self.collect_type(d, properties, functions),
                Node::Protocol { d, functions, .. } => {
                    let (name, parent) = match d {
                        DecProtocol::WithExtends {
                            name, extends_name, ..
                        } => (name, Some(extends_name.as_str())),
                        DecProtocol::NoExtends { name, .. } => (name, None),
                    };
                    let methods = functions
                        .iter()
                        .map(|f| {
                            let (name, args) = dec_func_parts(f);
                            (name, args.len())
                        })
                        .collect();
                    self.protocols.insert(name, ProtocolInfo { parent, methods });
                }
                Node::Expression(_) | Node::Error => {}
            }
        }
    }

    fn collect_type(
        &mut self,
        d: &'a DecType,
        properties: &'a Vec<(DecVar, Expr)>,
        functions: &'a Vec<Node>,
    ) {
        let (name, args, parent, parent_args): (&str, _, _, &[Expr]) = match d {
            DecType::WithInherits {
                name,
                args,
                inherits_name,
                inherits_args,
                ..
            } => (
                name,
                args,
                Some(inherits_name.as_str()).filter(|p| *p != OBJECT_TYPE),
                inherits_args,
            ),
            DecType::NoInherits { name, args, .. } => (name, args, None, &[]),
        };

        let mut methods = HashMap::new();
        for f in functions {
            if let Node::Function { d, body, .. } = f {
                let (method, args) = dec_func_parts(d);
                methods.insert(
                    method,
                    MethodInfo {
                        owner: name,
                        name: method,
                        args,
                        body,
                    },
                );
            }
        }

        self.types.insert(
            name,
            TypeInfo {
                parent,
                args: args.iter().map(dec_var_name).collect(),
                parent_args,
                properties: properties
                    .iter()
                    .map(|(d, init)| (dec_var_name(d), init))
                    .collect(),
                methods,
            },
        );
    }

    /// The closest implementation of a method, starting at `type_name`.
    pub fn find_method(&self, type_name: &str, method: &str) -> Option<&MethodInfo<'a>> {
        let mut current = Some(type_name);

        while let Some(name) = current {
            let info = self.types.get(name)?;
            if let Some(m) = info.methods.get(method) {
                return Some(m);
            }
            current = info.parent;
        }

        None
    }

    pub fn parent(&self, type_name: &str) -> Option<&'a str> {
        self.types.get(type_name).and_then(|info| info.parent)
    }

    /// The constructor arguments of a type, including inherited ones.
    pub fn constructor_args(&self, type_name: &str) -> Vec<&'a str> {
        let info = &self.types[type_name];

        match info.parent {
            Some(parent) if info.inherits_args() => self.constructor_args(parent),
            _ => info.args.clone(),
        }
    }

    pub fn is_subtype(&self, type_name: &str, ancestor: &str) -> bool {
        if ancestor == OBJECT_TYPE {
            return true;
        }

        let mut current = Some(type_name);
        while let Some(name) = current {
            if name == ancestor {
                return true;
            }
            current = self.parent(name);
        }

        false
    }

    /// Every method of a protocol, including the ones it extends.
    pub fn protocol_methods(&self, protocol: &str) -> Vec<(&'a str, usize)> {
        let mut methods = vec![];
        let mut current = Some(protocol);

        while let Some(name) = current {
            let Some(info) = self.protocols.get(name) else { break };
            methods.extend(info.methods.iter().cloned());
            current = info.parent;
        }

        methods
    }
}

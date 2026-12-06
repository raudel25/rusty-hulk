use crate::hulk_ast::Node;
use crate::hulk_semantic_check::checked_program::{Attribute, Method, Signature, TypeLayout};
use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::OBJECT_TYPE;
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    VarCollectorContext, VarCollectorContextRef,
};
use std::collections::HashMap;

/// The layouts of every type and protocol, and the signatures of the global
/// functions, once inference is done.
pub fn build_layouts(
    context: &TypeCollectorContext,
    program: &Vec<Node>,
) -> (HashMap<String, TypeLayout>, HashMap<String, Signature>) {
    context.collect_protocols_in_types();

    let mut builder = LayoutBuilder {
        all: context.get_types().into_iter().chain(context.get_protocols()).collect(),
        declared: declared_members(program),
        layouts: HashMap::new(),
    };

    for t in builder.all.clone() {
        builder.layout(&t);
    }

    let functions = program
        .iter()
        .filter_map(|node| match node {
            Node::Function { d, .. } => context.get_function(&d.name()),
            _ => None,
        })
        .map(|f| (HulkFunction::get_name(&f), signature(&f)))
        .collect();

    (builder.layouts, functions)
}

/// Properties and methods of each declared type, in declaration order.
fn declared_members(program: &Vec<Node>) -> HashMap<String, (Vec<String>, Vec<String>)> {
    program
        .iter()
        .filter_map(|node| match node {
            Node::Type {
                d,
                properties,
                functions,
                ..
            } => {
                let properties = properties.iter().map(|(p, _)| p.name()).collect();
                let methods = functions
                    .iter()
                    .filter_map(|f| match f {
                        Node::Function { d, .. } => Some(d.name()),
                        _ => None,
                    })
                    .collect();
                Some((d.name().clone(), (properties, methods)))
            }
            _ => None,
        })
        .collect()
}

struct LayoutBuilder {
    all: Vec<HulkTypeRef>,
    declared: HashMap<String, (Vec<String>, Vec<String>)>,
    layouts: HashMap<String, TypeLayout>,
}

impl LayoutBuilder {
    /// Builds the layout of `t` after its parent's, which it extends.
    fn layout(&mut self, t: &HulkTypeRef) -> TypeLayout {
        let name = HulkType::get_name(t);
        if let Some(layout) = self.layouts.get(&name) {
            return layout.clone();
        }

        let parent = HulkType::get_parent(t);
        let parent_layout = parent.as_ref().map(|p| self.layout(p));

        let (own_properties, own_methods) = match self.declared.get(&name) {
            Some((properties, methods)) => (properties.clone(), methods.clone()),
            // Builtin and generated types have no declaration order.
            None => {
                let mut properties: Vec<String> =
                    VarCollectorContext::get_variables(&HulkType::get_property_context(t))
                        .into_iter()
                        .map(|(name, _)| name)
                        .collect();
                let mut methods: Vec<String> = HulkType::get_own_functions(t)
                    .iter()
                    .map(HulkFunction::get_name)
                    .collect();
                properties.sort();
                methods.sort();
                (properties, methods)
            }
        };

        let mut attributes = parent_layout
            .as_ref()
            .map_or(vec![], |p| p.attributes.clone());
        for property in own_properties {
            let type_name = HulkType::get_property_state(t, &property)
                .and_then(|state| state.get_type())
                .map_or(OBJECT_TYPE.to_string(), |t| HulkType::get_name(&t));
            attributes.push(Attribute {
                owner: name.clone(),
                name: property,
                type_name,
            });
        }

        let mut methods = parent_layout.as_ref().map_or(vec![], |p| p.methods.clone());
        for method in own_methods {
            let Some(f) = HulkType::get_function(t, &method) else { continue };
            let own = Method {
                name: method.clone(),
                implementation: name.clone(),
                signature: signature(&f),
            };
            match methods.iter_mut().find(|m| m.name == method) {
                Some(slot) => *slot = own,
                None => methods.push(own),
            }
        }

        let constructor = HulkType::get_new_function(t)
            .map_or(vec![], |f| signature(&f).args);

        let mut conforms_to: Vec<String> = self
            .all
            .iter()
            .filter(|other| HulkType::is_subtype_of(t, other))
            .map(HulkType::get_name)
            .collect();
        conforms_to.sort();

        let layout = TypeLayout {
            name: name.clone(),
            is_protocol: HulkType::is_protocol(t),
            parent: parent.as_ref().map(HulkType::get_name),
            attributes,
            methods,
            constructor,
            conforms_to,
        };
        self.layouts.insert(name, layout.clone());
        layout
    }
}

/// Argument and return types of a function, annotated or inferred; `Object`
/// for the ones that are unknown, which only happens in invalid programs.
fn signature(f: &HulkFunctionRef) -> Signature {
    let var_context = HulkFunction::get_var_context(f);

    Signature {
        args: HulkFunction::get_args(f)
            .into_iter()
            .map(|(arg, annotation)| {
                let type_v = annotation.or_else(|| inferred(&var_context, &arg));
                (arg, type_name(type_v))
            })
            .collect(),
        return_type: type_name(HulkFunction::get_return_type(f)),
    }
}

fn inferred(context: &VarCollectorContextRef, name: &str) -> Option<HulkTypeRef> {
    VarCollectorContext::get_variable(context, name).and_then(|state| state.get_type())
}

fn type_name(t: Option<HulkTypeRef>) -> String {
    t.map_or(OBJECT_TYPE.to_string(), |t| HulkType::get_name(&t))
}

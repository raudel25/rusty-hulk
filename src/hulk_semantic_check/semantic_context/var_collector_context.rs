use crate::hulk_semantic_check::semantic_context::hulk_type::HulkTypeRef;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type VarCollectorContextRef = Rc<RefCell<VarCollectorContext>>;

struct VarCollectorContext {
    parent: Option<VarCollectorContextRef>,
    children: Vec<VarCollectorContextRef>,
    variables: HashMap<String, Option<HulkTypeRef>>,
}

impl VarCollectorContext {
    pub fn new() -> VarCollectorContextRef {
        Rc::new(RefCell::new(VarCollectorContext {
            parent: None,
            children: Vec::new(),
            variables: HashMap::new(),
        }))
    }

    pub fn new_with_parent(parent: VarCollectorContextRef) -> VarCollectorContextRef {
        Rc::new(RefCell::new(VarCollectorContext {
            parent: Some(parent),
            children: Vec::new(),
            variables: HashMap::new(),
        }))
    }

    pub fn new_child(context_ref: &VarCollectorContextRef) -> VarCollectorContextRef {
        let child = Self::new_with_parent(context_ref.clone());
        context_ref.borrow_mut().children.push(child.clone());
        child
    }
    
    pub fn get_children(context_ref: &VarCollectorContextRef) -> Vec<VarCollectorContextRef> {
        context_ref.borrow().children.clone()
    }

    pub fn get_variable(context_ref: &VarCollectorContextRef, name: &str) -> Option<Option<HulkTypeRef>> {
        let context_borrowed = context_ref.borrow();
        if let Some(var) = context_borrowed.variables.get(name) {
            return Some(var.clone());
        }

        if let Some(parent) = &context_borrowed.parent {
            return Self::get_variable(&parent, name);
        }

        None
    }

    pub fn has_variable(context_ref: &VarCollectorContextRef, name: &str) -> bool {
        Self::get_variable(context_ref, name).is_some()
    }

    pub fn get_variables(context_ref: &VarCollectorContextRef) -> Vec<(String, Option<HulkTypeRef>)> {
        context_ref.borrow().variables
            .iter()
            .map(|(name, var)| (name.clone(), var.clone()))
            .collect()
    }

    pub fn set_variable(context_ref: &VarCollectorContextRef, name: &str) {
        context_ref.borrow_mut().variables.insert(name.to_string(), None);
    }

    pub fn set_variable_with_type(context_ref: &VarCollectorContextRef, name: &str, type_ref: HulkTypeRef) {
        context_ref.borrow_mut().variables.insert(name.to_string(), Some(type_ref));
    }
}

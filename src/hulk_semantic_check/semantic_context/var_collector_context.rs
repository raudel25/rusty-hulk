use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type VarCollectorContextRef = Rc<RefCell<VarCollectorContext>>;

#[derive(Debug)]
pub struct VarCollectorContext {
    parent: Option<VarCollectorContextRef>,
    children: Vec<VarCollectorContextRef>,
    variables: HashMap<String, InferenceState>,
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
    
    pub fn add_child(
        context_ref: &VarCollectorContextRef,
        child: VarCollectorContextRef,
    ) {
        let mut context_borrowed = context_ref.borrow_mut();

        if !context_borrowed.children.iter().any(|c| Rc::ptr_eq(c, &child)) {
            context_borrowed.children.push(child.clone());
        }

        child.borrow_mut().parent = Some(context_ref.clone());
    }

    pub fn get_variable(
        context_ref: &VarCollectorContextRef,
        name: &str,
    ) -> Option<InferenceState> {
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

    pub fn get_variables(context_ref: &VarCollectorContextRef) -> Vec<(String, InferenceState)> {
        context_ref
            .borrow()
            .variables
            .iter()
            .map(|(name, var)| (name.clone(), var.clone()))
            .collect()
    }

    pub fn set_variable(context_ref: &VarCollectorContextRef, name: &str) {
        context_ref
            .borrow_mut()
            .variables
            .insert(name.to_string(), InferenceState::None);
    }

    /// Refines the state of an already declared variable in the scope where it
    /// was declared. Returns false if the variable is not declared.
    pub fn update_variable(
        context_ref: &VarCollectorContextRef,
        name: &str,
        new_state: InferenceState,
    ) -> bool {
        let mut current = Some(context_ref.clone());

        while let Some(context) = current {
            let mut context_borrowed = context.borrow_mut();

            if let Some(state) = context_borrowed.variables.get_mut(name) {
                state.replace(new_state);
                return true;
            }

            current = context_borrowed.parent.clone();
        }

        false
    }

    pub fn set_variable_with_state(
        context_ref: &VarCollectorContextRef,
        name: &str,
        new_state: InferenceState,
    ) {
        let mut context = context_ref.borrow_mut();

        if let Some(state) = context.variables.get_mut(name) {
            state.replace(new_state);
        } else {
            context.variables.insert(name.to_string(), new_state);
        }
    }
}

#[derive(Debug)]
pub enum InferenceState {
    Equal(HulkTypeRef),
    Parent(HulkTypeRef),
    Child(HulkTypeRef),
    Between(HulkTypeRef, HulkTypeRef),
    None,
}

impl Clone for InferenceState {
    fn clone(&self) -> Self {
        match self {
            InferenceState::Equal(type_ref) => InferenceState::Equal(type_ref.clone()),
            InferenceState::Parent(type_ref) => InferenceState::Parent(type_ref.clone()),
            InferenceState::Child(type_ref) => InferenceState::Child(type_ref.clone()),
            InferenceState::Between(parent, child) => {
                InferenceState::Between(parent.clone(), child.clone())
            }
            InferenceState::None => InferenceState::None,
        }
    }
}

impl InferenceState {
    /// Short description, used to detect when inference stops changing.
    pub fn describe(&self) -> String {
        let name = |t: &HulkTypeRef| HulkType::get_name(t);

        match self {
            InferenceState::Equal(t) => format!("={}", name(t)),
            InferenceState::Parent(t) => format!(">={}", name(t)),
            InferenceState::Child(t) => format!("<={}", name(t)),
            InferenceState::Between(p, c) => format!("{}..{}", name(c), name(p)),
            InferenceState::None => "?".to_string(),
        }
    }

    pub fn get_type(&self) -> Option<HulkTypeRef> {
        match self {
            InferenceState::Equal(type_ref)
            | InferenceState::Child(type_ref)
            | InferenceState::Parent(type_ref)
            | InferenceState::Between(type_ref, _) => Some(type_ref.clone()),
            InferenceState::None => None,
        }
    }

    pub fn has_type(&self) -> bool {
        match self {
            InferenceState::None => false,
            _ => true,
        }
    }
    pub fn replace(&mut self, new_state: InferenceState) {
        match (self.clone(), new_state) {
            (InferenceState::None, new_state) => *self = new_state,
            (_, InferenceState::None) => {}
            (InferenceState::Equal(_), _) => {}
            (InferenceState::Parent(state), InferenceState::Equal(new_state)) => {
                if HulkType::is_subtype_of(&state, &new_state) {
                    *self = InferenceState::Equal(new_state);
                }
            }
            (InferenceState::Child(state), InferenceState::Equal(new_state)) => {
                if HulkType::is_subtype_of(&new_state, &state) {
                    *self = InferenceState::Equal(new_state);
                }
            }
            (InferenceState::Between(state_p, state_c), InferenceState::Equal(new_state)) => {
                if HulkType::is_subtype_of(&new_state, &state_p)
                    && HulkType::is_subtype_of(&state_c, &new_state)
                {
                    *self = InferenceState::Equal(new_state);
                }
            }
            (InferenceState::Parent(state), InferenceState::Parent(new_state)) => {
                if HulkType::is_subtype_of(&state, &new_state) {
                    *self = InferenceState::Parent(new_state);
                }
            }
            (InferenceState::Child(state), InferenceState::Child(new_state)) => {
                if HulkType::is_subtype_of(&new_state, &state) {
                    *self = InferenceState::Child(new_state);
                }
            }
            (InferenceState::Parent(state), InferenceState::Child(new_state)) => {
                if HulkType::is_subtype_of(&new_state, &state) {
                    *self = InferenceState::Between(state, new_state);
                }
            }
            (InferenceState::Child(state), InferenceState::Parent(new_state)) => {
                if HulkType::is_subtype_of(&state, &new_state) {
                    *self = InferenceState::Between(new_state, state);
                }
            }
            (InferenceState::Between(state_p, state_c), InferenceState::Parent(new_state)) => {
                if HulkType::is_subtype_of(&new_state, &state_p)
                    && HulkType::is_subtype_of(&state_c, &new_state)
                {
                    *self = InferenceState::Between(new_state, state_c);
                }
            }
            (InferenceState::Between(state_p, state_c), InferenceState::Child(new_state)) => {
                if HulkType::is_subtype_of(&new_state, &state_p)
                    && HulkType::is_subtype_of(&state_c, &new_state)
                {
                    *self = InferenceState::Between(state_p, new_state);
                }
            }
            (_, _) => {}
        }
    }
}

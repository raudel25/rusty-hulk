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

    /// Declares a variable in this scope, replacing any previous state.
    pub fn declare_variable(context_ref: &VarCollectorContextRef, name: &str, state: InferenceState) {
        context_ref
            .borrow_mut()
            .variables
            .insert(name.to_string(), state);
    }

    /// The scope where a visible variable is declared.
    pub fn find_declaring_context(
        context_ref: &VarCollectorContextRef,
        name: &str,
    ) -> Option<VarCollectorContextRef> {
        let mut current = Some(context_ref.clone());

        while let Some(context) = current {
            if context.borrow().variables.contains_key(name) {
                return Some(context);
            }

            current = context.borrow().parent.clone();
        }

        None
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
    /// The type is exactly this one (annotated, or fixed by its usage).
    Equal(HulkTypeRef),
    /// Lower bound: values of this type flow into the variable.
    Parent(HulkTypeRef),
    /// Upper bound: the variable is used where this type is expected.
    Child(HulkTypeRef),
    /// Upper and lower bound, in that order.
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

    /// The most precise known type: the type of the values the variable holds.
    pub fn get_type(&self) -> Option<HulkTypeRef> {
        match self {
            InferenceState::Equal(type_ref)
            | InferenceState::Child(type_ref)
            | InferenceState::Parent(type_ref)
            | InferenceState::Between(_, type_ref) => Some(type_ref.clone()),
            InferenceState::None => None,
        }
    }

    /// The most general type the variable accepts, if its usage restricts it.
    pub fn upper_bound(&self) -> Option<HulkTypeRef> {
        match self {
            InferenceState::Equal(type_ref)
            | InferenceState::Child(type_ref)
            | InferenceState::Between(type_ref, _) => Some(type_ref.clone()),
            InferenceState::Parent(_) | InferenceState::None => None,
        }
    }

    pub fn has_type(&self) -> bool {
        match self {
            InferenceState::None => false,
            _ => true,
        }
    }

    /// Combines the current state with new information. Incompatible
    /// information is ignored here; the check pass reports it.
    pub fn replace(&mut self, new_state: InferenceState) {
        let sub = HulkType::is_subtype_of;
        let join = |a: &HulkTypeRef, b: &HulkTypeRef| HulkType::minimum_subtype(a, b);

        let next = match (self.clone(), new_state) {
            (InferenceState::None, new_state) => Some(new_state),
            (_, InferenceState::None) | (InferenceState::Equal(_), _) => None,

            (InferenceState::Parent(lower), InferenceState::Equal(t)) if sub(&lower, &t) => {
                Some(InferenceState::Equal(t))
            }
            (InferenceState::Child(upper), InferenceState::Equal(t)) if sub(&t, &upper) => {
                Some(InferenceState::Equal(t))
            }
            (InferenceState::Between(upper, lower), InferenceState::Equal(t))
                if sub(&lower, &t) && sub(&t, &upper) =>
            {
                Some(InferenceState::Equal(t))
            }

            (InferenceState::Parent(lower), InferenceState::Parent(t)) => {
                join(&lower, &t).map(InferenceState::Parent)
            }
            (InferenceState::Child(upper), InferenceState::Child(t)) if sub(&t, &upper) => {
                Some(InferenceState::Child(t))
            }

            (InferenceState::Parent(lower), InferenceState::Child(upper))
            | (InferenceState::Child(upper), InferenceState::Parent(lower))
                if sub(&lower, &upper) =>
            {
                Some(InferenceState::Between(upper, lower))
            }

            (InferenceState::Between(upper, lower), InferenceState::Parent(t)) => {
                join(&lower, &t)
                    .filter(|lower| sub(lower, &upper))
                    .map(|lower| InferenceState::Between(upper, lower))
            }
            (InferenceState::Between(upper, lower), InferenceState::Child(t))
                if sub(&t, &upper) && sub(&lower, &t) =>
            {
                Some(InferenceState::Between(t, lower))
            }

            _ => None,
        };

        if let Some(next) = next {
            *self = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::hulk_pre_defined_types;
    use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;

    fn types() -> (HulkTypeRef, HulkTypeRef, HulkTypeRef) {
        let mut context = TypeCollectorContext::new();
        hulk_pre_defined_types(&mut context);

        (
            context.get_hulk_type("Object").unwrap(),
            context.get_hulk_type("Number").unwrap(),
            context.get_hulk_type("String").unwrap(),
        )
    }

    fn combine(first: InferenceState, second: InferenceState) -> String {
        let mut state = first;
        state.replace(second);
        state.describe()
    }

    #[test]
    fn lower_bounds_join() {
        let (_, number, string) = types();

        assert_eq!(
            combine(InferenceState::Parent(number), InferenceState::Parent(string)),
            ">=Object"
        );
    }

    #[test]
    fn compatible_bounds_make_an_interval() {
        let (object, number, _) = types();

        assert_eq!(
            combine(
                InferenceState::Child(object.clone()),
                InferenceState::Parent(number.clone())
            ),
            "Number..Object"
        );
        assert_eq!(
            combine(InferenceState::Parent(number), InferenceState::Child(object)),
            "Number..Object"
        );
    }

    #[test]
    fn conflicting_bounds_are_ignored() {
        let (object, number, _) = types();

        // An Object flows in, but it is used as a Number.
        assert_eq!(
            combine(InferenceState::Parent(object), InferenceState::Child(number)),
            ">=Object"
        );
    }

    #[test]
    fn interval_narrows() {
        let (object, number, string) = types();
        let interval = || InferenceState::Between(object.clone(), number.clone());

        assert_eq!(
            combine(interval(), InferenceState::Child(number.clone())),
            "Number..Number"
        );
        assert_eq!(combine(interval(), InferenceState::Child(string)), "Number..Object");
        assert_eq!(combine(interval(), InferenceState::Equal(number)), "=Number");
    }
}

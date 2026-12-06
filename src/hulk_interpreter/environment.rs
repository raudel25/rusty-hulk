use crate::hulk_interpreter::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type ScopeRef<'a> = Rc<Scope<'a>>;

/// A scope of variables. Lambdas keep a reference to the scope where they are
/// created, so assignments are seen inside and outside of them.
pub struct Scope<'a> {
    variables: RefCell<HashMap<&'a str, Value<'a>>>,
    parent: Option<ScopeRef<'a>>,
}

impl<'a> Scope<'a> {
    pub fn root() -> ScopeRef<'a> {
        Rc::new(Scope {
            variables: RefCell::new(HashMap::new()),
            parent: None,
        })
    }

    pub fn child(parent: &ScopeRef<'a>) -> ScopeRef<'a> {
        Rc::new(Scope {
            variables: RefCell::new(HashMap::new()),
            parent: Some(parent.clone()),
        })
    }

    pub fn declare(&self, name: &'a str, value: Value<'a>) {
        self.variables.borrow_mut().insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<Value<'a>> {
        if let Some(value) = self.variables.borrow().get(name) {
            return Some(value.clone());
        }
        self.parent.as_ref().and_then(|parent| parent.get(name))
    }

    /// Assigns an existing variable; returns false if it is not declared.
    pub fn assign(&self, name: &str, value: Value<'a>) -> bool {
        if let Some(slot) = self.variables.borrow_mut().get_mut(name) {
            *slot = value;
            return true;
        }
        match &self.parent {
            Some(parent) => parent.assign(name, value),
            None => false,
        }
    }
}

/// The method being executed: `self`, the type that declares the method
/// (whose properties `self` can use) and its name (which `base` refers to).
#[derive(Clone, Default)]
pub struct Frame<'a> {
    pub self_value: Option<Value<'a>>,
    pub owner: Option<&'a str>,
    pub method: Option<&'a str>,
}

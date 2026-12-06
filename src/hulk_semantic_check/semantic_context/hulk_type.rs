use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    InferenceState, VarCollectorContext, VarCollectorContextRef,
};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::OBJECT_TYPE;
use std::collections::HashSet;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type HulkTypeRef = Rc<RefCell<HulkType>>;

#[derive(Debug)]
pub struct HulkType {
    name: String,
    is_protocol: bool,
    parent: Option<HulkTypeRef>,
    new_function: Option<HulkFunctionRef>,
    protocols: HashMap<String, HulkTypeRef>,
    functions: HashMap<String, HulkFunctionRef>,
    property_context: VarCollectorContextRef,
}

impl PartialEq for HulkType {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for HulkType {}

impl HulkType {
    pub fn new(name: String, is_protocol: bool) -> HulkTypeRef {
        Rc::new(RefCell::new(Self {
            name,
            is_protocol,
            parent: None,
            new_function: None,
            protocols: HashMap::new(),
            functions: HashMap::new(),
            property_context: VarCollectorContext::new(),
        }))
    }

    pub fn new_with_father(name: String, parent: HulkTypeRef, is_protocol: bool) -> HulkTypeRef {
        Rc::new(RefCell::new(Self {
            name,
            is_protocol,
            parent: Some(parent),
            new_function: None,
            protocols: HashMap::new(),
            functions: HashMap::new(),
            property_context: VarCollectorContext::new(),
        }))
    }
    
    pub fn get_property_context(type_ref: &HulkTypeRef) -> VarCollectorContextRef {
        type_ref.borrow().property_context.clone()
    }

    pub fn set_parent(type_ref: &HulkTypeRef, parent: HulkTypeRef) {
        type_ref.borrow_mut().parent = Some(parent);
    }

    pub fn get_new_function(type_ref: &HulkTypeRef) -> Option<HulkFunctionRef> {
        type_ref.borrow_mut().new_function.clone()
    }

    pub fn set_new_function(type_ref: &HulkTypeRef, new_function: HulkFunctionRef) {
        type_ref.borrow_mut().new_function = Some(new_function);
    }

    pub fn get_parent(type_ref: &HulkTypeRef) -> Option<HulkTypeRef> {
        type_ref.borrow().parent.clone()
    }

    pub fn get_name(type_ref: &HulkTypeRef) -> String {
        type_ref.borrow().name.clone()
    }

    pub fn set_name(type_ref: &HulkTypeRef, name: String) {
        type_ref.borrow_mut().name = name;
    }

    pub fn is_protocol(type_ref: &HulkTypeRef) -> bool {
        type_ref.borrow().is_protocol
    }

    /// Type of a property (or method value) declared in the type or one of its
    /// ancestors.
    pub fn get_property(type_ref: &HulkTypeRef, name: &str) -> Option<HulkTypeRef> {
        let property_context = Self::get_property_context(type_ref);

        if let Some(state) = VarCollectorContext::get_variable(&property_context, name) {
            return state.get_type();
        }

        Self::get_parent(type_ref).and_then(|parent| Self::get_property(&parent, name))
    }

    /// Inference state of a property declared in the type or an ancestor.
    pub fn get_property_state(type_ref: &HulkTypeRef, name: &str) -> Option<InferenceState> {
        let property_context = Self::get_property_context(type_ref);

        if let Some(state) = VarCollectorContext::get_variable(&property_context, name) {
            return Some(state);
        }

        Self::get_parent(type_ref).and_then(|parent| Self::get_property_state(&parent, name))
    }

    /// The type, itself or an ancestor, that declares a property.
    pub fn get_property_owner(type_ref: &HulkTypeRef, name: &str) -> Option<HulkTypeRef> {
        let property_context = Self::get_property_context(type_ref);

        if VarCollectorContext::get_variable(&property_context, name).is_some() {
            return Some(type_ref.clone());
        }

        Self::get_parent(type_ref).and_then(|parent| Self::get_property_owner(&parent, name))
    }

    /// Refines the state of a property in the type that declares it. Returns
    /// false if no ancestor declares it.
    pub fn update_property(type_ref: &HulkTypeRef, name: &str, state: InferenceState) -> bool {
        let property_context = Self::get_property_context(type_ref);

        if VarCollectorContext::update_variable(&property_context, name, state.clone()) {
            return true;
        }

        match Self::get_parent(type_ref) {
            Some(parent) => Self::update_property(&parent, name, state),
            None => false,
        }
    }

    pub fn get_function(type_ref: &HulkTypeRef, name: &str) -> Option<HulkFunctionRef> {
        let type_borrowed = type_ref.borrow();

        if let Some(func) = type_borrowed.functions.get(name) {
            return Some(func.clone());
        }

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);
            return Self::get_function(&parent_clone, name);
        }

        None
    }

    /// The closest type, starting at `type_ref`, that defines the function.
    pub fn get_function_owner(type_ref: &HulkTypeRef, name: &str) -> Option<HulkTypeRef> {
        if type_ref.borrow().functions.contains_key(name) {
            return Some(type_ref.clone());
        }

        let parent = type_ref.borrow().parent.clone();
        parent.and_then(|parent| Self::get_function_owner(&parent, name))
    }

    pub fn has_function(type_ref: &HulkTypeRef, name: &str) -> bool {
        HulkType::get_function(type_ref, name).is_some()
    }

    pub fn get_functions(type_ref: &HulkTypeRef) -> Vec<HulkFunctionRef> {
        let type_borrowed = type_ref.borrow();

        let mut functions = Vec::new();

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);

            functions.extend(Self::get_functions(&parent_clone));
        } else {
            drop(type_borrowed);
        }

        let type_borrowed = type_ref.borrow();
        functions.extend(type_borrowed.functions.values().cloned());

        functions
    }

    /// Functions declared in the type itself, without the inherited ones.
    pub fn get_own_functions(type_ref: &HulkTypeRef) -> Vec<HulkFunctionRef> {
        type_ref.borrow().functions.values().cloned().collect()
    }

    pub fn set_function(type_ref: &HulkTypeRef, funcion: HulkFunctionRef) {
        type_ref
            .borrow_mut()
            .functions
            .insert(HulkFunction::get_name(&funcion), funcion);
    }

    pub fn set_function_with_name(type_ref: &HulkTypeRef, name: String, funcion: HulkFunctionRef) {
        type_ref.borrow_mut().functions.insert(name, funcion);
    }

    pub fn get_protocol(type_ref: &HulkTypeRef, name: &str) -> Option<HulkTypeRef> {
        let type_borrowed = type_ref.borrow();

        if let Some(prop) = type_borrowed.protocols.get(name) {
            return Some(prop.clone());
        }

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);
            return Self::get_protocol(&parent_clone, name);
        }

        None
    }

    pub fn has_protocol(type_ref: &HulkTypeRef, name: &str) -> bool {
        HulkType::get_protocol(type_ref, name).is_some()
    }

    pub fn get_protocols(type_ref: &HulkTypeRef) -> Vec<HulkTypeRef> {
        let type_borrowed = type_ref.borrow();

        let mut protocols = Vec::new();

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);

            protocols.extend(Self::get_protocols(&parent_clone));
        } else {
            drop(type_borrowed);
        }

        let type_borrowed = type_ref.borrow();
        protocols.extend(type_borrowed.protocols.values().cloned());

        protocols
    }

    pub fn set_protocol(type_ref: &HulkTypeRef, protocol: HulkTypeRef) {
        type_ref
            .borrow_mut()
            .protocols
            .insert(HulkType::get_name(&protocol), protocol);
    }

    pub fn clear_protocols(type_ref: &HulkTypeRef) {
        type_ref.borrow_mut().protocols.clear();
    }

    pub fn is_subtype_of(type_ref: &HulkTypeRef, other: &HulkTypeRef) -> bool {
        // Every value is an Object, also protocols and function values, which
        // have no parent.
        let other_is_object = {
            let other = other.borrow();
            other.name == OBJECT_TYPE && !other.is_protocol
        };

        other_is_object || Self::is_subtype_of_visiting(type_ref, other, &mut vec![])
    }

    /// Protocols can conform to each other in both directions, so the types
    /// already visited are skipped to avoid looping.
    fn is_subtype_of_visiting(
        type_ref: &HulkTypeRef,
        other: &HulkTypeRef,
        visited: &mut Vec<HulkTypeRef>,
    ) -> bool {
        if Rc::ptr_eq(type_ref, other) {
            return true;
        }

        if visited.iter().any(|v| Rc::ptr_eq(v, type_ref)) {
            return false;
        }
        visited.push(type_ref.clone());

        let (parent, protocols) = {
            let type_borrowed = type_ref.borrow();
            let protocols: Vec<HulkTypeRef> = type_borrowed.protocols.values().cloned().collect();
            (type_borrowed.parent.clone(), protocols)
        };

        parent
            .into_iter()
            .chain(protocols)
            .any(|ancestor| Self::is_subtype_of_visiting(&ancestor, other, visited))
    }

    pub fn minimum_subtype(a: &HulkTypeRef, b: &HulkTypeRef) -> Option<HulkTypeRef> {
        if Self::is_subtype_of(a, b) {
            return Some(b.clone());
        }

        if Self::is_subtype_of(b, a) {
            return Some(a.clone());
        }

        let mut ancestor = Self::get_parent(a);

        while let Some(current) = ancestor {
            if Self::is_subtype_of(b, &current) {
                return Some(current);
            }

            ancestor = Self::get_parent(&current);
        }

        // Types without parents (functions and lambdas) only share protocols.
        // Pick one only when it is unambiguous.
        let mut common = Self::get_protocols(a)
            .into_iter()
            .filter(|p| Self::is_subtype_of(b, p));

        match (common.next(), common.next()) {
            (Some(protocol), None) => Some(protocol),
            _ => None,
        }
    }

    pub fn detect_father_cycle(
        type_ref: &HulkTypeRef,
        black: &mut HashSet<String>,
        grey: &mut HashSet<String>,
    ) -> bool {
        let type_borrowed = type_ref.borrow();
        let name = type_borrowed.name.clone();
        if grey.contains(&type_borrowed.name) {
            return true;
        }

        if black.contains(&type_borrowed.name) {
            return false;
        }

        grey.insert(name.clone());

        let ok = if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);
            HulkType::detect_father_cycle(&parent_clone, black, grey)
        } else {
            false
        };

        if !ok {
            grey.remove(&name);
        }
        black.insert(name);

        ok
    }

    pub fn can_collect_protocol_in_type(t: &HulkTypeRef, p: &HulkTypeRef) -> bool {
        for f in HulkType::get_functions(p) {
            let ft = HulkType::get_function(t, HulkFunction::get_name(&f).as_str());

            if let Some(ft) = ft {
                let args = HulkFunction::get_args(&f);

                if args.iter().any(|v| v.1.is_none()) {
                    return false;
                }

                let exprs = args.iter().map(|v| v.1.clone().unwrap()).collect();

                if !HulkFunction::can_evaluate(&ft, exprs) {
                    return false;
                }

                if let Some(return_type) = HulkFunction::get_return_type(&ft) {
                    if !HulkType::is_subtype_of(
                        &return_type,
                        &HulkFunction::get_return_type(&f).unwrap(),
                    ) {
                        return false;
                    }
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }

        true
    }
}

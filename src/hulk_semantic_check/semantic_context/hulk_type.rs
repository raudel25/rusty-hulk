use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    VarCollectorContext, VarCollectorContextRef,
};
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
    properties: HashMap<String, HulkTypeRef>,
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
            properties: HashMap::new(),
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
            properties: HashMap::new(),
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

    pub fn is_protocol(type_ref: &HulkTypeRef) -> bool {
        type_ref.borrow().is_protocol
    }

    pub fn get_property(type_ref: &HulkTypeRef, name: &str) -> Option<HulkTypeRef> {
        let type_borrowed = type_ref.borrow();

        if let Some(prop) = type_borrowed.properties.get(name) {
            return Some(prop.clone());
        }

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);
            return Self::get_property(&parent_clone, name);
        }

        None
    }

    pub fn has_property(type_ref: &HulkTypeRef, name: &str) -> bool {
        HulkType::get_property(type_ref, name).is_some()
    }

    pub fn get_properties(type_ref: &HulkTypeRef) -> Vec<HulkTypeRef> {
        let type_borrowed = type_ref.borrow();

        let mut properties = Vec::new();

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);

            properties.extend(Self::get_properties(&parent_clone));
        } else {
            drop(type_borrowed);
        }

        let type_borrowed = type_ref.borrow();
        properties.extend(type_borrowed.properties.values().cloned());

        properties
    }

    pub fn set_property(type_ref: &HulkTypeRef, name: String, property: HulkTypeRef) {
        type_ref.borrow_mut().properties.insert(name, property);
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

    pub fn is_subtype_of(type_ref: &HulkTypeRef, other: &HulkTypeRef) -> bool {
        if Self::get_name(type_ref) == Self::get_name(other) {
            return true;
        }

        let type_borrowed = type_ref.borrow();
        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);
            if Self::is_subtype_of(&parent_clone, other) {
                return true;
            }
        }

        let type_borrowed = type_ref.borrow();
        let protocols = type_borrowed.protocols.iter().map(|v| v.1);

        for protocol in protocols {
            if Self::is_subtype_of(protocol, other) {
                return true;
            }
        }

        false
    }

    pub fn minimum_subtype(a: &HulkTypeRef, b: &HulkTypeRef) -> Option<HulkTypeRef> {
        todo!()
    }

    // pub fn minimum_subtype<'b>(a: &HulkTypeRef, b: &HulkTypeRef) -> Option<HulkTypeRef> {
    //     let ancestors_a = a.borrow().get_ancestors();
    //     let ancestors_b = b.borrow().get_ancestors();
    //     for ancestor_a in &ancestors_a {
    //         for ancestor_b in &ancestors_b {
    //             if ancestor_a == ancestor_b {
    //                 return Some(ancestor_a.clone());
    //             }
    //         }
    //     }
    //
    //     //TODO: protocols
    //
    //     None
    // }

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

    // fn get_ancestors(&self) -> Vec<HulkTypeRef> {
    //     let mut ancestors = vec![];
    //
    //     if let Some(ref father_ref) = self.father {
    //         ancestors.push(father_ref.clone()); // Clonamos el Rc
    //
    //         let father_borrow = father_ref.borrow();
    //         ancestors.extend(father_borrow.get_ancestors());
    //     }
    //
    //     ancestors
    // }
}

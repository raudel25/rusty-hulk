use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    vec,
};
use std::cell::Ref;
use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};

pub type HulkTypeRef = Rc<RefCell<HulkType>>;

#[derive(Debug)]
pub struct HulkType {
    pub name: String,
    pub is_protocol: bool,
    parent: Option<HulkTypeRef>,
    new_function: Option<HulkFunctionRef>,
    protocols: HashMap<String, HulkTypeRef>,
    functions: HashMap<String, HulkFunctionRef>,
    properties: HashMap<String, HulkTypeRef>,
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
            properties: HashMap::new()
        }))
    }

    pub fn new_with_father(name: String, parent: HulkTypeRef, is_protocol: bool) -> HulkTypeRef {
       Rc::new(RefCell::new( Self {
            name,
            is_protocol,
            parent: Some(parent),
            new_function: None,
            protocols: HashMap::new(),
            functions: HashMap::new(),
            properties: HashMap::new()
        }))
    }

    pub fn set_parent(type_ref: &HulkTypeRef, parent: HulkTypeRef) {
        type_ref.borrow_mut().parent = Some(parent);
    }

    pub fn set_new_function(type_ref: &HulkTypeRef, new_function: HulkFunctionRef) {
        type_ref.borrow_mut().new_function = Some(new_function);
    }

    pub fn get_name(type_ref: &HulkTypeRef) -> String {
        type_ref.borrow().name.clone()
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

    pub fn get_properties(type_ref: &HulkTypeRef) -> Vec<HulkTypeRef> {
        let type_borrowed = type_ref.borrow();

        let mut properties = Vec::new();

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);

            properties.extend(Self::get_properties(&parent_clone));
        }else { drop(type_borrowed); }

        let type_borrowed = type_ref.borrow();
        properties.extend(type_borrowed
            .properties
            .values()
            .cloned());

        properties
    }

    pub fn set_property(
        type_ref: &HulkTypeRef,
        name: String,
        property: HulkTypeRef,
    ) {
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

    pub fn get_functions(type_ref: &HulkTypeRef) -> Vec<HulkFunctionRef> {
        let type_borrowed = type_ref.borrow();

        let mut functions = Vec::new();

        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);

            functions.extend(Self::get_functions(&parent_clone));
        }else { drop(type_borrowed); }

        let type_borrowed = type_ref.borrow();
        functions.extend(type_borrowed
            .functions
            .values()
            .cloned());

        functions
    }

    pub fn set_function(
        type_ref: &HulkTypeRef,
        name: String,
        funcion: HulkFunctionRef,
    ) {
        type_ref.borrow_mut().functions
            .insert(name, funcion);
    }

    pub fn add_protocol(&mut self, protocol: HulkTypeRef) {
        self.protocols
            .insert(protocol.clone().borrow().name.clone(), protocol);
    }

    pub fn get_protocol(&self, name: &str) -> Option<HulkTypeRef> {
        self.protocols.get(name).cloned()
    }
    
    pub fn get_protocols(&self) -> Vec<HulkTypeRef> {
        self.protocols.values().cloned().collect()
    }

    pub fn is_subtype_of(type_ref: &HulkTypeRef, other: &HulkTypeRef) -> bool {
        if Self::get_name(type_ref) == Self::get_name(other) {
            return true;
        }

        let type_borrowed = type_ref.borrow();
        if let Some(parent) = &type_borrowed.parent {
            let parent_clone = parent.clone();
            drop(type_borrowed);
            return Self::is_subtype_of(&parent_clone, other);
        }

        false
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
    // 
    // pub fn detect_father_cycle(&self, mask: &mut HashSet<String>) -> bool {
    //     if mask.contains(&self.name) {
    //         return true;
    //     }
    // 
    //     if self.father.is_none() {
    //         return false;
    //     }
    // 
    //     mask.insert(self.name.clone());
    // 
    //     return self
    //         .father
    //         .clone()
    //         .unwrap()
    //         .borrow()
    //         .detect_father_cycle(mask);
    // }
    // 
    // pub fn can_collect_protocol_in_type(t: &HulkTypeRef, p: &HulkTypeRef) -> bool {
    //     for f in &p.borrow().get_functions() {
    //         let ft = t.borrow().get_function(&f.borrow().name);
    // 
    //         if ft.clone().is_none() || ft.clone().unwrap().borrow().return_type.is_none() {
    //             return false;
    //         }
    // 
    //         if ft
    //             .clone()
    //             .unwrap()
    //             .borrow()
    //             .args
    //             .iter()
    //             .any(|v| v.1.is_none())
    //         {
    //             return false;
    //         }
    // 
    //         let exprs: Vec<HulkTypeRef> = ft
    //             .clone()
    //             .unwrap()
    //             .borrow()
    //             .args
    //             .iter()
    //             .map(|v| v.1.clone().unwrap())
    //             .collect();
    // 
    //         if !f.borrow().can_evaluate(exprs) {
    //             return false;
    //         }
    //         
    //         if ft.clone().unwrap().borrow().return_type.is_none()
    //             || !f
    //                 .clone()
    //                 .borrow()
    //                 .return_type
    //                 .clone()
    //                 .unwrap()
    //                 .borrow()
    //                 .is_subtype_of(&ft.clone().unwrap().borrow().return_type.clone().unwrap())
    //         {
    //             return false;
    //         }
    //     }
    // 
    //     true
    // }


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

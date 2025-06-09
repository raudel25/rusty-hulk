use std::{
    borrow::Borrow,
    cell::RefCell,
    clone,
    collections::{HashMap, HashSet},
    rc::Rc,
    vec,
};

use super::{HulkFunction, HulkFunctionRef};

pub type HulkTypeRef = Rc<RefCell<HulkType>>;

pub struct HulkType {
    pub name: String,
    pub is_protocol: bool,
    father: Option<HulkTypeRef>,
    new_function: Option<HulkFunctionRef>,
    protocols: HashMap<String, HulkTypeRef>,
    functions: HashMap<String, HulkFunctionRef>,
    properties: Vec<(String, HulkTypeRef)>,
}

impl PartialEq for HulkType {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for HulkType {}

impl HulkType {
    pub fn new(name: String, is_protocol: bool) -> Self {
        Self {
            name,
            is_protocol,
            father: None,
            new_function: None,
            protocols: HashMap::new(),
            functions: HashMap::new(),
            properties: vec![], // Inicializa las propiedades como un vector vacío
        }
    }

    pub fn new_with_father(name: String, father: HulkTypeRef, is_protocol: bool) -> Self {
        Self {
            name,
            is_protocol,
            father: Some(father),
            new_function: None,
            protocols: HashMap::new(),
            functions: HashMap::new(),
            properties: vec![], // Inicializa las propiedades como un vector vacío
        }
    }

    pub fn new_ref(value: HulkType) -> HulkTypeRef {
        Rc::new(RefCell::new(value))
    }

    pub fn set_father(&mut self, father: HulkTypeRef) {
        self.father = Some(father);
    }

    pub fn set_new_function(&mut self, new_function: HulkFunction) {
        self.new_function = Some(HulkFunction::new_ref(new_function));
    }

    pub fn add_protocol(&mut self, protocol: HulkTypeRef) {
        let r=protocol.borrow();
        self.protocols
            .insert(, protocol);
    }

    pub fn get_protocol(&self, name: &str) -> Option<HulkTypeRef> {
        self.protocols.get(name).cloned()
    }

    pub fn add_function(&mut self, function: HulkFunction) {
        self.functions
            .insert(function.name.clone(), HulkFunction::new_ref(function));
    }

    pub fn add_function_ref(&mut self, function: HulkFunctionRef) {
        self.functions
            .insert(function.clone().borrow().name.clone(), function);
    }

    pub fn get_function(&self, name: &str) -> Option<HulkFunctionRef> {
        self.functions.get(name).cloned()
    }

    pub fn add_property(&mut self, property: (String, HulkTypeRef)) {
        self.properties.push(property);
    }

    pub fn get_functions(&self) -> Vec<HulkFunctionRef> {
        self.functions.values().cloned().collect()
    }

    pub fn get_protocols(&self) -> Vec<HulkTypeRef> {
        self.protocols.values().cloned().collect()
    }

    fn get_ancestors(&self) -> Vec<HulkTypeRef> {
        let mut ancestors = vec![];

        if let Some(ref father_ref) = self.father {
            ancestors.push(father_ref.clone()); // Clonamos el Rc

            let father_borrow = father_ref.borrow();
            ancestors.extend(father_borrow.get_ancestors());
        }

        ancestors
    }

    pub fn is_subtype_of(&self, other: &HulkTypeRef) -> bool {
        if self.name == other.borrow().name {
            return true;
        }
        if let Some(ref father) = self.father {
            if father.borrow().is_subtype_of(other.clone()) {
                return true;
            }
        }
        for protocol in &self.protocols {
            if protocol.borrow().is_subtype_of(other.clone()) {
                return true;
            }
        }
        false
    }

    pub fn minimum_subtype<'b>(a: &HulkTypeRef, b: &HulkTypeRef) -> Option<HulkTypeRef> {
        let ancestors_a = a.borrow().get_ancestors();
        let ancestors_b = b.borrow().get_ancestors();
        for ancestor_a in &ancestors_a {
            for ancestor_b in &ancestors_b {
                if ancestor_a == ancestor_b {
                    return Some(ancestor_a.clone());
                }
            }
        }

        //TODO: protocols

        None
    }

    pub fn detect_father_cycle(&self, mask: &mut HashSet<String>) -> bool {
        if mask.contains(&self.name) {
            return true;
        }

        if self.father.is_none() {
            return false;
        }

        mask.insert(self.name.clone());

        return self
            .father
            .clone()
            .unwrap()
            .borrow()
            .detect_father_cycle(mask);
    }

    // pub fn can_collect_protocol_in_type(t: &HulkTypeRef, p: &HulkTypeRef) -> bool {
    //     for f in &p.borrow().get_functions() {
    //         let ft = t.borrow().get_function(&f.borrow().name);

    //         if ft.clone().is_none() || ft.clone().unwrap().borrow().return_type.is_none() {
    //             return false;
    //         }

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

    //         let exprs: Vec<HulkTypeRef> = ft
    //             .clone()
    //             .unwrap()
    //             .borrow()
    //             .args
    //             .iter()
    //             .map(|v| v.1.clone().unwrap())
    //             .collect();

    //         // if !f.borrow().can_evaluate(exprs) {
    //         //     return false;
    //         // }

    //         // if ft.clone().unwrap().borrow().return_type.is_none()
    //         //     || !f
    //         //         .borrow()
    //         //         .return_type
    //         //         .unwrap()
    //         //         .borrow()
    //         //         .is_subtype_of(ft.borrow().return_type.as_ref().unwrap())
    //         // {
    //         //     return false;
    //         // }
    //     }

    //     true
    // }
}

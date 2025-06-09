use std::collections::HashMap;

use super::{HulkFunction, HulkFunctionRef, HulkType, HulkTypeRef};

pub struct TypeCollectorContext {
    types: HashMap<String, HulkTypeRef>,
    functions: HashMap<String, HulkFunctionRef>,
    protocols: HashMap<String, HulkTypeRef>,
}

impl TypeCollectorContext {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
            functions: HashMap::new(),
            protocols: HashMap::new(),
        }
    }

    pub fn get_types(&self) -> Vec<HulkTypeRef> {
        self.types.values().cloned().collect()
    }

    pub fn get_protocols(&self) -> Vec<HulkTypeRef> {
        self.protocols.values().cloned().collect()
    }

    pub fn get_functions(&self) -> Vec<HulkFunctionRef> {
        self.functions.values().cloned().collect()
    }

    pub fn add_type(&mut self, name: String, hulk_type: HulkType) {
        self.types.insert(name, HulkType::new_ref(hulk_type));
    }

    pub fn add_function(&mut self, name: String, function: HulkFunction) {
        self.functions.insert(name, HulkFunction::new_ref(function));
    }

    pub fn add_protocol(&mut self, name: String, protocol: HulkType) {
        self.protocols.insert(name, HulkType::new_ref(protocol));
    }

    pub fn add_type_ref(&mut self, name: String, hulk_type: HulkTypeRef) {
        self.types.insert(name, hulk_type);
    }

    pub fn add_function_ref(&mut self, name: String, function: HulkFunctionRef) {
        self.functions.insert(name, function);
    }

    pub fn add_protocol_ref(&mut self, name: String, protocol: HulkTypeRef) {
        self.protocols.insert(name, protocol);
    }

    pub fn get_type(&self, name: &str) -> Option<HulkTypeRef> {
        self.types.get(name).cloned()
    }

    pub fn get_function(&self, name: &str) -> Option<HulkFunctionRef> {
        self.functions.get(name).cloned()
    }

    pub fn get_protocol(&self, name: &str) -> Option<HulkTypeRef> {
        self.protocols.get(name).cloned()
    }

    pub fn is_valid_hulk_type(&self, name: &str) -> bool {
        self.types.contains_key(name) || self.protocols.contains_key(name)
    }

    pub fn get_hulk_type(&self, name: &str) -> Option<HulkTypeRef> {
        self.get_type(name).or(self.get_protocol(name))
    }
}

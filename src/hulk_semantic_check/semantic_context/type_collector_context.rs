use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    VarCollectorContext, VarCollectorContextRef,
};
use std::collections::HashMap;
use std::rc::Rc;

pub struct TypeCollectorContext {
    types: HashMap<String, HulkTypeRef>,
    functions: HashMap<String, HulkFunctionRef>,
    pub main_context: VarCollectorContextRef,
}

impl TypeCollectorContext {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
            functions: HashMap::new(),
            main_context: VarCollectorContext::new(),
        }
    }

    pub fn get_type(&self, name: &str) -> Option<HulkTypeRef> {
        if let Some(value) = self.types.get(name) {
            if !HulkType::is_protocol(value) {
                return Some(value.clone());
            }
        }

        None
    }

    pub fn has_type(&self, name: &str) -> bool {
        self.get_type(name).is_some()
    }

    pub fn get_types(&self) -> Vec<HulkTypeRef> {
        self.types
            .values()
            .cloned()
            .filter(|v| !HulkType::is_protocol(v))
            .collect()
    }

    pub fn set_type(&mut self, type_ref: HulkTypeRef) {
        self.types.insert(HulkType::get_name(&type_ref), type_ref);
    }

    pub fn get_protocol(&self, name: &str) -> Option<HulkTypeRef> {
        if let Some(value) = self.types.get(name) {
            if HulkType::is_protocol(value) {
                return Some(value.clone());
            }
        }

        None
    }

    pub fn has_protocol(&self, name: &str) -> bool {
        self.get_protocol(name).is_some()
    }

    pub fn get_protocols(&self) -> Vec<HulkTypeRef> {
        self.types
            .values()
            .cloned()
            .filter(|v| HulkType::is_protocol(v))
            .collect()
    }

    pub fn set_protocol(&mut self, type_ref: HulkTypeRef) {
        self.types.insert(HulkType::get_name(&type_ref), type_ref);
    }

    pub fn get_hulk_type(&self, name: &str) -> Option<HulkTypeRef> {
        self.types.get(name).cloned()
    }

    pub fn has_hulk_type(&self, name: &str) -> bool {
        self.get_hulk_type(name).is_some()
    }

    pub fn get_hulk_types(&self) -> Vec<HulkTypeRef> {
        self.types.values().cloned().collect()
    }

    pub fn get_function(&self, name: &str) -> Option<HulkFunctionRef> {
        self.functions.get(name).cloned()
    }

    pub fn has_function(&self, name: &str) -> bool {
        self.get_function(name).is_some()
    }

    pub fn get_functions(&self) -> Vec<HulkFunctionRef> {
        self.functions.values().cloned().collect()
    }

    /// Registers in every type, and in every protocol, the protocols it
    /// structurally conforms to. A protocol conforms to another if every type
    /// that conforms to it would conform to the other (spec).
    pub fn collect_protocols_in_types(&self) {
        let protocols = self.get_protocols();

        for t in self.get_types().iter().chain(&protocols) {
            for p in &protocols {
                if Rc::ptr_eq(t, p) || HulkType::has_protocol(t, HulkType::get_name(p).as_str()) {
                    continue;
                }
                if HulkType::can_collect_protocol_in_type(t, p) {
                    HulkType::set_protocol(t, p.clone())
                }
            }
        }
    }

    pub fn set_function(&mut self, function_ref: HulkFunctionRef) {
        self.functions
            .insert(HulkFunction::get_name(&function_ref), function_ref);
    }
}

use std::collections::HashMap;
use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunctionRef;
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};

pub struct TypeCollectorContext {
    types: HashMap<String, HulkTypeRef>,
    functions: HashMap<String, HulkFunctionRef>,
}

impl TypeCollectorContext {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
            functions: HashMap::new(),
        }
    }
    
    pub fn get_type(&self, name: &str) -> Option<HulkTypeRef> {
      if let Some(value)= self.types.get(name){
          if !HulkType::is_protocol(value) { return  Some(value.clone()); }
      }
        
        None
    }
    
    pub  fn get_types(&self) -> Vec<HulkTypeRef> {
        self.types.values().cloned().filter(|v| !HulkType::is_protocol(v)).collect()
    }
    
    pub fn set_type(&mut self,type_ref: HulkTypeRef) {
        self.types.insert(HulkType::get_name(&type_ref), type_ref);
    }

    pub fn get_protocol(&self, name: &str) -> Option<HulkTypeRef> {
        if let Some(value)= self.types.get(name){
            if HulkType::is_protocol(value) { return  Some(value.clone()); }
        }

        None
    }

    pub  fn get_protocols(&self) -> Vec<HulkTypeRef> {
        self.types.values().cloned().filter(|v| !HulkType::is_protocol(v)).collect()
    }

    pub fn set_protocol(&mut self,type_ref: HulkTypeRef) {
        self.types.insert(HulkType::get_name(&type_ref), type_ref);
    }
}

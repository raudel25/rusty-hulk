use std::collections::HashMap;

use super::{HulkFunction, HulkType};

pub struct TypeCollectorContext {
    pub types: HashMap<String, HulkType<'static>>,
    pub functions: HashMap<String, HulkFunction<'static>>,
    pub protocols: HashMap<String, HulkType<'static>>,
}

impl TypeCollectorContext {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
            functions: HashMap::new(),
            protocols: HashMap::new(),
        }
    }

    pub fn add_type(&mut self, name: String, hulk_type: HulkType<'static>) {
        self.types.insert(name, hulk_type);
    }

    pub fn add_function(&mut self, name: String, function: HulkFunction<'static>) {
        self.functions.insert(name, function);
    }

    pub fn add_protocol(&mut self, name: String, protocol: HulkType<'static>) {
        self.protocols.insert(name, protocol);
    }
}

pub fn collect_types(
    context: &mut TypeCollectorContext,
    types: Vec<(String, HulkType<'static>)>,
) {
    for (name, hulk_type) in types {
        context.add_type(name, hulk_type);
    }
}

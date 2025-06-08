use std::collections::HashMap;

use crate::hulk_visitor::NodeVisitor;

use super::{HulkFunction, HulkType, SemanticError};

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

    pub fn get_type(&self, name: &str) -> Option<&HulkType<'static>> {
        self.types.get(name)
    }

    pub fn get_function(&self, name: &str) -> Option<&HulkFunction<'static>> {
        self.functions.get(name)
    }

    pub fn get_protocol(&self, name: &str) -> Option<&HulkType<'static>> {
        self.protocols.get(name)
    }
}

pub struct TypeCollector<'a> {
    pub context: &'a mut TypeCollectorContext,
}

impl<'a> TypeCollector<'a> {
    pub fn new(context: &'a mut TypeCollectorContext) -> Self {
        Self { context }
    }
}

impl NodeVisitor<Result<(), SemanticError>> for TypeCollector<'_> {
    fn visit_expr(&mut self, _: &crate::hulk_ast::Expr) -> Result<(), SemanticError> {
        Ok(())
    }

    fn visit_function(
        &mut self,
        _: &crate::hulk_ast::DecFunc,
        _: &crate::hulk_ast::Expr,
        _: &crate::hulk_ast::Span,
    ) -> Result<(), SemanticError> {
        Ok(())
    }

    fn visit_type(
        &mut self,
        d: &crate::hulk_ast::DecType,
        _: &Vec<(crate::hulk_ast::DecVar, crate::hulk_ast::Expr)>,
        _: &Vec<crate::hulk_ast::Node>,
        _: &crate::hulk_ast::Span,
    ) -> Result<(), SemanticError> {
        match d {
            crate::hulk_ast::DecType::WithInherits { name, span, .. }
            | crate::hulk_ast::DecType::NoInherits { name, span, .. } => {
                let t = self.context.get_type(name);

                if !t.is_none() {
                    return Err(SemanticError::new(
                        format!("Type '{}' already exists", name),
                        span.clone(),
                    ));
                }

                Ok(())
            }
        }
    }

    fn visit_protocol(
        &mut self,
        d: &crate::hulk_ast::DecProtocol,
        _: &Vec<crate::hulk_ast::DecFunc>,
        _: &crate::hulk_ast::Span,
    ) -> Result<(), SemanticError> {
        match d {
            crate::hulk_ast::DecProtocol::WithExtends { name, span, .. }
            | crate::hulk_ast::DecProtocol::NoExtends { name, span } => {
                let t = self.context.get_protocol(name);

                if !t.is_none() {
                    return Err(SemanticError::new(
                        format!("Protocol '{}' already exists", name),
                        span.clone(),
                    ));
                }

                Ok(())
            }
        }
    }
}

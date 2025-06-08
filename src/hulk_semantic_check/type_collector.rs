use crate::hulk_visitor::NodeVisitor;

use super::{HulkType, SemanticError, TypeCollectorContext};

pub struct TypeCollector<'a> {
    context: &'a mut TypeCollectorContext,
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

                self.context
                    .add_type(name.clone(), HulkType::new(name.clone()));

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

                self.context
                    .add_protocol(name.clone(), HulkType::new(name.clone()));

                Ok(())
            }
        }
    }
}

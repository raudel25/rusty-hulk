use crate::hulk_semantic_check::semantic_context::hulk_type::HulkType;
use crate::hulk_visitor::NodeVisitor;

use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::SemanticError;

pub struct TypeCollector<'a> {
    context: &'a mut TypeCollectorContext,
    pub errors: Vec<SemanticError>,
}

impl<'a> TypeCollector<'a> {
    pub fn new(context: &'a mut TypeCollectorContext) -> Self {
        Self {
            context,
            errors: vec![],
        }
    }
}

impl NodeVisitor<bool> for TypeCollector<'_> {
    fn visit_main(&mut self, _: &crate::hulk_ast::Expr) -> bool {
        true
    }

    fn visit_function(
        &mut self,
        _: &crate::hulk_ast::DecFunc,
        _: &crate::hulk_ast::Expr,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        true
    }

    fn visit_type(
        &mut self,
        d: &crate::hulk_ast::DecType,
        _: &Vec<(crate::hulk_ast::DecVar, crate::hulk_ast::Expr)>,
        _: &Vec<crate::hulk_ast::Node>,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        match d {
            crate::hulk_ast::DecType::WithInherits { name, span, .. }
            | crate::hulk_ast::DecType::NoInherits { name, span, .. } => {
                if self.context.has_type(name) {
                    self.errors.push(SemanticError::new(
                        format!("Type with name '{}' already exists", name),
                        span.clone(),
                    ));
                    return false;
                }

                if self.context.has_protocol(name) {
                    self.errors.push(SemanticError::new(
                        format!("Protocol with name '{}' already exists", name),
                        span.clone(),
                    ));
                    return false;
                }

                self.context.set_type(HulkType::new(name.clone(),false));
                    
                true
            }
        }
    }

    fn visit_protocol(
        &mut self,
        d: &crate::hulk_ast::DecProtocol,
        _: &Vec<crate::hulk_ast::DecFunc>,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        match d {
            crate::hulk_ast::DecProtocol::WithExtends { name, span, .. }
            | crate::hulk_ast::DecProtocol::NoExtends { name, span } => {
                if self.context.has_type(name) {
                    self.errors.push(SemanticError::new(
                        format!("Type with name '{}' already exists", name),
                        span.clone(),
                    ));
                    return false;
                }

                if self.context.has_protocol(name) {
                    self.errors.push(SemanticError::new(
                        format!("Protocol with name '{}' already exists", name),
                        span.clone(),
                    ));
                    return false;
                }

                self.context.set_type(HulkType::new(name.clone(),true));
                
                true
            }
        }
    }

    fn visit_error(&mut self) -> bool {
        false
    }
}

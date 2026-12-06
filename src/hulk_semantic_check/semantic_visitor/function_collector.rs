use crate::hulk_ast::{DecFunc, DecType, DecVar};
use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{
    BOOLEAN_TYPE, NUMBER_TYPE, OBJECT_TYPE, STRING_TYPE,
};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_visitor::type_inference::NEW_FUNCTION;
use crate::hulk_semantic_check::semantic_visitor::visit_helper::{visit_dec_var, visit_imp_type};
use crate::hulk_semantic_check::SemanticError;
use crate::hulk_visitor::NodeVisitor;

pub struct FunctionCollector<'a> {
    context: &'a mut TypeCollectorContext,
    current_type: Option<HulkTypeRef>,
    pub errors: Vec<SemanticError>,
    /// Types that declare no arguments and pass none to their parent, so they
    /// take the constructor arguments of their parent.
    pub inherits_constructor: Vec<String>,
}

impl<'a> FunctionCollector<'a> {
    pub fn new(context: &'a mut TypeCollectorContext) -> Self {
        Self {
            context,
            current_type: None,
            errors: vec![],
            inherits_constructor: vec![],
        }
    }

    fn visit_dec_func(&mut self, d: &crate::hulk_ast::DecFunc) -> bool {
        let mut ok = true;
        if let Some(current_type) = &self.current_type {
            if HulkType::has_function(current_type, d.name().as_str()) {
                self.errors.push(SemanticError::new(
                    format!(
                        "Function with name {} already declared in {} {}",
                        d.name(),
                        if HulkType::is_protocol(current_type) {
                            "protocol"
                        } else {
                            "type"
                        },
                        HulkType::get_name(current_type)
                    ),
                    d.span().clone(),
                ));
                ok = false;
            }

            if HulkType::is_protocol(current_type) && !self.check_protocol_dec_func(d) {
                ok = false;
            }
        } else {
            if self.context.has_function(d.name().as_str()) {
                self.errors.push(SemanticError::new(
                    format!("Function with name {} already declared", d.name(),),
                    d.span().clone(),
                ));
                ok = false;
            }
        }

        let type_v = match d {
            DecFunc::WithType { type_v, .. } => {
                let r = visit_imp_type(self.context, type_v);
                if r.is_err() {
                    self.errors.push(r.clone().err().unwrap());
                    ok = false;

                    None
                } else {
                    Some(r.unwrap())
                }
            }
            DecFunc::NoType { .. } => None,
            _ => None,
        };

        if !self.check_duplicate_args(d.name().as_str(), &d.args()) {
            ok = false;
        }

        match d {
            DecFunc::WithType { name, args, .. } | DecFunc::NoType { name, args, .. } => {
                let mut value = vec![];

                args.iter().for_each(|d| {
                    let r = visit_dec_var(self.context, d);
                    if r.is_err() {
                        self.errors.push(r.err().unwrap());
                        ok = false;
                    } else {
                        value.push(r.unwrap())
                    }
                });

                let value = HulkFunction::new(name.clone(), value, type_v);

                if let Some(current_type) = &self.current_type {
                    HulkType::set_function(current_type, value)
                } else {
                    self.context.set_function(value)
                }
            }
            _ => {}
        }
        ok
    }

    fn check_duplicate_args(&mut self, func_name: &str, args: &Vec<DecVar>) -> bool {
        let mut ok = true;

        for (i, arg) in args.iter().enumerate() {
            if args[..i].iter().any(|prev| prev.name() == arg.name()) {
                self.errors.push(SemanticError::new(
                    format!(
                        "Argument {} is already declared in {}",
                        arg.name(),
                        func_name
                    ),
                    arg.span(),
                ));
                ok = false;
            }
        }

        ok
    }

    fn check_protocol_dec_func(&mut self, d: &DecFunc) -> bool {
        let mut ok = true;

        if let DecFunc::NoType { name, span, .. } = d {
            self.errors.push(SemanticError::new(
                format!("Protocol function {} must declare its return type", name),
                span.clone(),
            ));
            ok = false;
        }

        for arg in d.args() {
            if let DecVar::NoType { name, span } = arg {
                self.errors.push(SemanticError::new(
                    format!(
                        "Argument {} of protocol function {} must declare its type",
                        name,
                        d.name()
                    ),
                    span.clone(),
                ));
                ok = false;
            }
        }

        ok
    }
}

impl<'a> NodeVisitor<bool> for FunctionCollector<'a> {
    fn visit_main(&mut self, _: &crate::hulk_ast::Expr) -> bool {
        true
    }

    fn visit_function(
        &mut self,
        d: &DecFunc,
        _: &crate::hulk_ast::Expr,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        self.visit_dec_func(d)
    }

    fn visit_type(
        &mut self,
        d: &crate::hulk_ast::DecType,
        _: &Vec<(crate::hulk_ast::DecVar, crate::hulk_ast::Expr)>,
        functions: &Vec<crate::hulk_ast::Node>,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        let mut ok = true;

        let name = d.name().clone();

        self.current_type = self.context.get_type(&name);
        let current_type = self.current_type.clone().unwrap();

        if !self.check_duplicate_args(name.as_str(), d.agrs()) {
            ok = false;
        }

        if let DecType::WithInherits {
            args,
            inherits_args,
            ..
        } = d
        {
            if args.is_empty() && inherits_args.is_empty() {
                self.inherits_constructor.push(name.clone());
            }
        }

        let mut args = vec![];
        for arg in d.agrs() {
            match visit_dec_var(self.context, arg) {
                Ok(arg) => args.push(arg),
                Err(e) => {
                    ok = false;
                    self.errors.push(e)
                }
            };
        }
        let f = HulkFunction::new(NEW_FUNCTION.to_string(), args, Some(current_type.clone()));
        HulkType::set_new_function(&current_type, f);

        for f in functions {
            ok = self.visit_node(f) && ok;
        }

        ok = match d {
            crate::hulk_ast::DecType::WithInherits {
                inherits_name,
                span,
                ..
            } if [NUMBER_TYPE, STRING_TYPE, BOOLEAN_TYPE].contains(&inherits_name.as_str()) => {
                self.errors.push(SemanticError::new(
                    format!("Type {} cannot inherit from {}", name, inherits_name),
                    span.clone(),
                ));
                false
            }
            crate::hulk_ast::DecType::WithInherits {
                inherits_name,
                span,
                ..
            } => {
                let parent = self.context.get_type(inherits_name);

                if let Some(parent) = parent {
                    HulkType::set_parent(&self.current_type.clone().unwrap(), parent);
                    true
                } else {
                    self.errors.push(SemanticError::new(
                        format!("Type with name '{}' does not exist", inherits_name),
                        span.clone(),
                    ));
                    false
                }
            }
            crate::hulk_ast::DecType::NoInherits { .. } => {
                let object = self.context.get_type(OBJECT_TYPE).unwrap();
                HulkType::set_parent(&current_type, object);
                true
            }
        } && ok;

        self.current_type = None;

        ok
    }

    fn visit_protocol(
        &mut self,
        d: &crate::hulk_ast::DecProtocol,
        functions: &Vec<DecFunc>,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        let mut ok = true;

        let name = d.name().clone();

        self.current_type = self.context.get_protocol(&name);

        for f in functions {
            ok = self.visit_dec_func(f) && ok;
        }

        ok = match d {
            crate::hulk_ast::DecProtocol::WithExtends {
                extends_name, span, ..
            } => {
                let parent = self.context.get_protocol(extends_name);

                if let Some(parent) = parent {
                    HulkType::set_parent(&self.current_type.clone().unwrap(), parent);
                    true
                } else {
                    self.errors.push(SemanticError::new(
                        format!("Protocol with name '{}' does not exist", extends_name),
                        span.clone(),
                    ));
                    false
                }
            }
            crate::hulk_ast::DecProtocol::NoExtends { .. } => true,
        } && ok;

        self.current_type = None;

        ok
    }

    fn visit_error(&mut self) -> bool {
        false
    }
}

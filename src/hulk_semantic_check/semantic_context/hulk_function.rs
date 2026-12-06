use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    VarCollectorContext, VarCollectorContextRef,
};
use std::{cell::RefCell, rc::Rc};

pub type HulkFunctionRef = Rc<RefCell<HulkFunction>>;

#[derive(Debug, Clone)]
pub struct HulkFunction {
    name: String,
    args: Vec<(String, Option<HulkTypeRef>)>,
    return_type: Option<HulkTypeRef>,
    var_context: VarCollectorContextRef,
}

impl PartialEq for HulkFunction {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for HulkFunction {}

impl HulkFunction {
    pub fn new(
        name: String,
        args: Vec<(String, Option<HulkTypeRef>)>,
        return_type: Option<HulkTypeRef>,
    ) -> HulkFunctionRef {
        Rc::new(RefCell::new(Self {
            name,
            args,
            return_type,
            var_context: VarCollectorContext::new(),
        }))
    }

    pub fn get_var_context(func_ref: &HulkFunctionRef) -> VarCollectorContextRef {
        func_ref.borrow().var_context.clone()
    }
    
    pub fn set_var_context(func_ref: &HulkFunctionRef, var_context: VarCollectorContextRef) {
        func_ref.borrow_mut().var_context = var_context;
    }
    
    pub fn get_name(func_ref: &HulkFunctionRef) -> String {
        func_ref.borrow().name.clone()
    }

    pub fn get_return_type(func_ref: &HulkFunctionRef) -> Option<HulkTypeRef> {
        func_ref.borrow().return_type.clone()
    }

    pub fn has_return_type(func_ref: &HulkFunctionRef) -> bool {
        func_ref.borrow().return_type.is_some()
    }

    pub fn set_return_type(func_ref: &HulkFunctionRef, return_type: HulkTypeRef) {
        func_ref.borrow_mut().return_type = Some(return_type);
    }

    pub fn get_type_arg(func_ref: &HulkFunctionRef, name: &str) -> Option<Option<HulkTypeRef>> {
        func_ref
            .borrow()
            .args
            .iter()
            .find(|(arg_name, _)| arg_name == name)
            .map(|(_, t)| t.clone())
    }

    pub fn set_type_arg(func_ref: &HulkFunctionRef, name: String, type_ref: HulkTypeRef) {
        let mut func_borrowed = func_ref.borrow_mut();

        match func_borrowed.args.iter_mut().find(|(arg_name, _)| *arg_name == name) {
            Some((_, t)) => *t = Some(type_ref),
            None => func_borrowed.args.push((name, Some(type_ref))),
        }
    }

    pub fn get_args(func_ref: &HulkFunctionRef) -> Vec<(String, Option<HulkTypeRef>)> {
        func_ref.borrow().args.clone()
    }

    pub fn can_evaluate(func_ref: &HulkFunctionRef, exprs: Vec<HulkTypeRef>) -> bool {
        let func_borrowed = func_ref.borrow();

        if func_borrowed.args.len() != exprs.len() {
            return false;
        }

        for (i, (name, annotation)) in func_borrowed.args.iter().enumerate() {
            let param_type = annotation.clone().or_else(|| {
                VarCollectorContext::get_variable(&func_borrowed.var_context, name)
                    .and_then(|state| state.get_type())
            });

            match param_type {
                Some(param_type) if HulkType::is_subtype_of(&exprs[i], &param_type) => {}
                _ => return false,
            }
        }

        true
    }
}

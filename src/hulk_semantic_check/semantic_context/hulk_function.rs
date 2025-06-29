use std::{cell::RefCell, rc::Rc};
use std::collections::HashMap;
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};

pub type HulkFunctionRef = Rc<RefCell<HulkFunction>>;

#[derive(Debug, Clone)]
pub struct HulkFunction {
    pub name: String,
    pub args: HashMap<String, Option<HulkTypeRef>>,
    pub return_type: Option<HulkTypeRef>,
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
        args: HashMap<String, Option<HulkTypeRef>>,
        return_type: Option<HulkTypeRef>,
    ) -> HulkFunctionRef {
       Rc::new(RefCell::new(Self {
            name,
            args,return_type,
        }))
    }

    pub fn can_evaluate(func_ref:&HulkFunctionRef, exprs: Vec<HulkTypeRef>) -> bool {
        let func_borrowed=func_ref.borrow();
        
        if func_borrowed.args.len() != exprs.len() {
            return false;
        }
        
        for (i, param) in func_borrowed.args.iter().enumerate() {
            if let Some(param_type) = &param.1 {
                if ! HulkType::is_subtype_of( param_type,&exprs[i]) {
                    return false;
                }
            } else {
                return false;
            }
        }
        
        true
    }
}

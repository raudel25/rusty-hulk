use std::{cell::RefCell, rc::Rc};

use super::HulkTypeRef;

pub type HulkFunctionRef = Rc<RefCell<HulkFunction>>;

pub struct HulkFunction {
    pub name: String,
    args: Vec<(String, Option<HulkTypeRef>)>,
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
        args: Vec<(String, Option<HulkTypeRef>)>,
        return_type: Option<HulkTypeRef>,
    ) -> Self {
        Self {
            name,
            args,
            return_type,
        }
    }

    pub fn new_ref(value: HulkFunction) -> HulkFunctionRef {
        Rc::new(RefCell::new(value))
    }

    pub fn can_evaluate(&self, exprs: Vec<HulkTypeRef>) -> bool {
        if self.args.len() != exprs.len() {
            return false;
        }
        for (i, param) in self.args.iter().enumerate() {
            if let Some(param_type) = &param.1 {
                if !param_type.borrow().is_subtype_of(exprs[i].clone()) {
                    return false;
                }
            } else {
                // If the parameter is None, we assume it can accept any type
                continue;
            }
        }
        true
    }
}

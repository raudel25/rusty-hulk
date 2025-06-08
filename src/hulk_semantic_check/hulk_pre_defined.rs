use super::{HulkFunction, HulkFunctionRef, HulkType, HulkTypeRef};
use std::cell::RefCell;
use std::rc::Rc;

pub fn hulk_pre_defined() -> (Vec<HulkTypeRef>, Vec<HulkTypeRef>, Vec<HulkFunctionRef>) {
    let object = new_type("Object",false);
    let string = new_type_with_father("String", &object, false);
    let number = new_type_with_father("Number", &object, false);
    let boolean = new_type_with_father("Boolean", &object,false);
    let iterable = new_type("Iterable", true);

    let equals = new_function(
        "equals",
        vec![("object".to_string(), Some(object.clone()))],
        Some(boolean.clone()),
    );
    let to_string = new_function("toString", vec![], Some(string.clone()));
    let hash = new_function("hash", vec![], Some(number.clone()));

    let next = new_function("next", vec![], Some(boolean.clone()));
    let current = new_function("current", vec![], Some(object.clone()));
    let reset = new_function("reset", vec![], Some(boolean.clone()));

    let print = new_function(
        "print",
        vec![("object".to_string(), Some(object.clone()))],
        Some(object.clone()),
    );

    add_methods(&object, &[equals.clone(), to_string.clone(), hash.clone()]);
    add_methods(&iterable, &[next.clone(), current.clone(), reset.clone()]);

    (
        vec![object, string, number, boolean],
        vec![iterable],
        vec![print],
    )
}

fn new_type(name: &str, is_protocol: bool) -> HulkTypeRef {
    Rc::new(RefCell::new(HulkType::new(name.to_string(), is_protocol)))
}

fn new_type_with_father(name: &str, father: &HulkTypeRef, is_protocol: bool) -> HulkTypeRef {
    Rc::new(RefCell::new(HulkType::new_with_father(
        name.to_string(),
        father.clone(),
        is_protocol,
    )))
}

fn new_function(
    name: &str,
    args: Vec<(String, Option<HulkTypeRef>)>,
    return_type: Option<HulkTypeRef>,
) -> HulkFunctionRef {
    Rc::new(RefCell::new(HulkFunction::new(
        name.to_string(),
        args,
        return_type,
    )))
}

fn add_methods(target: &HulkTypeRef, funcs: &[HulkFunctionRef]) {
    let mut target_borrow = target.borrow_mut();
    for f in funcs {
        target_borrow.add_function_ref(f.clone());
    }
}

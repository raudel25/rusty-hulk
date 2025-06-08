use super::{HulkFunction, HulkType};

pub fn hulk_pre_defined() -> (
    Vec<&'static HulkType<'static>>,
    Vec<&'static HulkType<'static>>,
    Vec<&'static HulkFunction<'static>>,
) {
    let object = leak_type(HulkType::new("Object".to_string(), None));
    let string = leak_type(HulkType::new("String".to_string(), Some(object)));
    let number = leak_type(HulkType::new("Number".to_string(), Some(object)));
    let boolean = leak_type(HulkType::new("Boolean".to_string(), Some(object)));
    let iterable = leak_type(HulkType::new("Iterable".to_string(), None));

    let equals = leak_function(HulkFunction::new(
        "equals".to_string(),
        vec![Some(object)],
        Some(boolean),
    ));
    let to_string = leak_function(HulkFunction::new(
        "toString".to_string(),
        vec![],
        Some(string),
    ));
    let hash = leak_function(HulkFunction::new(
        "hash".to_string(),
        vec![Some(object)],
        Some(number),
    ));

    let next = leak_function(HulkFunction::new("next".to_string(), vec![], Some(boolean)));
    let current = leak_function(HulkFunction::new("current".to_string(), vec![], Some(object)));
    let reset = leak_function(HulkFunction::new("reset".to_string(), vec![], Some(boolean)));

    let print = leak_function(HulkFunction::new(
        "print".to_string(),
        vec![Some(object)],
        Some(object),
    ));

    // Mutación segura encapsulada
    add_methods(object, &[equals, to_string, hash]);
    add_methods(iterable, &[next, current, reset]);

    (
        vec![object, string, number, boolean],
        vec![iterable],
        vec![print],
    )
}

fn leak_type(type_box: HulkType<'static>) -> &'static HulkType<'static> {
    Box::leak(Box::new(type_box))
}

fn leak_function(func_box: HulkFunction<'static>) -> &'static HulkFunction<'static> {
    Box::leak(Box::new(func_box))
}

fn add_methods(target: &'static HulkType<'static>, funcs: &[&'static HulkFunction<'static>]) {
    unsafe {
        let mutable = (target as *const HulkType as *mut HulkType<'static>)
            .as_mut()
            .unwrap();
        for f in funcs {
            mutable.add_function(*f);
        }
    }
}

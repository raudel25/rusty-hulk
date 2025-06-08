use super::{HulkFunction, HulkType};

// pub fn hulk_pre_defined() -> (
//     Vec<&'static HulkType<'static>>,
//     Vec<&'static HulkType<'static>>,
//     Vec<&'static HulkFunction<'static>>,
// ) {
//     let object = leak_type(HulkType::new("Object".to_string()));
//     let string = leak_type(HulkType::new_with_father("String".to_string(), object));
//     let number = leak_type(HulkType::new_with_father("Number".to_string(), object));
//     let boolean = leak_type(HulkType::new_with_father("Boolean".to_string(), object));
//     let iterable = leak_type(HulkType::new("Iterable".to_string()));

//     let equals = leak_function(HulkFunction::new(
//         leak_name("equals"),
//         vec![Some(object)],
//         Some(boolean),
//     ));
//     let to_string = leak_function(HulkFunction::new(
//         leak_name("toString"),
//         vec![],
//         Some(string),
//     ));
//     let hash = leak_function(HulkFunction::new(
//         leak_name("hash"),
//         vec![Some(object)],
//         Some(number),
//     ));

//     let next = leak_function(HulkFunction::new(
//         leak_name("next"),
//         vec![],
//         Some(boolean),
//     ));
//     let current = leak_function(HulkFunction::new(
//         leak_name("current"),
//         vec![],
//         Some(object),
//     ));
//     let reset = leak_function(HulkFunction::new(
//         leak_name("reset"),
//         vec![],
//         Some(boolean),
//     ));

//     let print = leak_function(HulkFunction::new(
//         leak_name("print"),
//         vec![Some(object)],
//         Some(object),
//     ));

//     // Mutación segura encapsulada
//     add_methods(object, &[equals, to_string, hash]);
//     add_methods(iterable, &[next, current, reset]);

//     (
//         vec![object, string, number, boolean],
//         vec![iterable],
//         vec![print],
//     )
// }

// fn leak_name(name: &str) -> &'static String {
//     Box::leak(Box::new(name.to_string()))
// }

// fn leak_type(type_box: HulkType<'static>) -> &'static HulkType<'static> {
//     Box::leak(Box::new(type_box))
// }

// fn leak_function(func_box: HulkFunction<'static>) -> &'static HulkFunction<'static> {
//     Box::leak(Box::new(func_box))
// }

// fn add_methods(target: &'static HulkType<'static>, funcs: &[&'static HulkFunction<'static>]) {
//     unsafe {
//         let mutable = (target as *const HulkType as *mut HulkType<'static>)
//             .as_mut()
//             .unwrap();
//         // for f in funcs {
//         //     mutable.add_function(**f);
//         // }
//     }
// }

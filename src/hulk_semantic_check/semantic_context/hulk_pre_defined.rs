use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_type::HulkType;
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;

pub const object_type: &str = "Object";
pub const string_type: &str = "String";
pub const number_type: &str = "Number";
pub const boolean_type: &str = "Boolean";

pub const iterable_protocol: &str = "Iterable";
pub const indexable_protocol: &str = "Indexable";
pub const comparable_function: &str = "Comparable";

pub const to_string_function: &str = "toString";
pub const hash_function: &str = "hash";
pub const equals_function: &str = "equals";

pub const reset_function: &str = "reset";
pub const next_function: &str = "next";
pub const current_function: &str = "current";

pub const get_index_function: &str = "getIndex";
pub const set_index_function: &str = "setIndex";

pub const compare_to_function: &str = "compareTo";

pub fn hulk_pre_defined_types(context: &mut TypeCollectorContext) {
    let object = HulkType::new(object_type.to_string(), false);
    let string = HulkType::new_with_father(string_type.to_string(), object.clone(), false);
    let number = HulkType::new_with_father(number_type.to_string(), object.clone(), false);
    let boolean = HulkType::new_with_father(boolean_type.to_string(), object.clone(), false);

    let iterable = HulkType::new(iterable_protocol.to_string(), true);
    let indexable = HulkType::new(indexable_protocol.to_string(), true);
    let comparable = HulkType::new(comparable_function.to_string(), true);

    let to_string = HulkFunction::new(to_string_function.to_string(), vec![], Some(string.clone()));
    let hash = HulkFunction::new(hash_function.to_string(), vec![], Some(number.clone()));
    let equals = HulkFunction::new(
        equals_function.to_string(),
        vec![("value".to_string(), Some(object.clone()))],
        Some(boolean.clone()),
    );

    let reset = HulkFunction::new(reset_function.to_string(), vec![], Some(boolean.clone()));
    let next = HulkFunction::new(next_function.to_string(), vec![], Some(boolean.clone()));
    let current = HulkFunction::new(current_function.to_string(), vec![], Some(boolean.clone()));

    let get_index = HulkFunction::new(
        get_index_function.to_string(),
        vec![("value".to_string(), Some(number.clone()))],
        Some(object.clone()),
    );
    let set_index = HulkFunction::new(
        set_index_function.to_string(),
        vec![("value".to_string(), Some(number.clone()))],
        Some(object.clone()),
    );
    
    let compare_to = HulkFunction::new(
        compare_to_function.to_string(),
        vec![("value".to_string(), Some(object.clone()))],
        Some(number.clone()),
    );

    context.set_type(object.clone());
    context.set_type(string);
    context.set_type(number);
    context.set_type(boolean);

    context.set_protocol(iterable.clone());
    context.set_protocol(indexable.clone());
    context.set_protocol(comparable.clone());
    
    HulkType::set_function(&object, to_string);
    HulkType::set_function(&object, hash);
    HulkType::set_function(&object, equals);
    
    HulkType::set_function(&iterable,reset);
    HulkType::set_function(&iterable, next);
    HulkType::set_function(&iterable, current);
    
    HulkType::set_function(&indexable, get_index);
    HulkType::set_function(&indexable, set_index);
    
    HulkType::set_function(&comparable, compare_to);
}
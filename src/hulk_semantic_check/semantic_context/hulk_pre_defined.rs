use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_type::HulkType;
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;

pub const OBJECT_TYPE: &str = "Object";
pub const STRING_TYPE: &str = "String";
pub const NUMBER_TYPE: &str = "Number";
pub const BOOLEAN_TYPE: &str = "Boolean";

pub const ITERABLE_PROTOCOL: &str = "Iterable";
pub const INDEXABLE_PROTOCOL: &str = "Indexable";
pub const COMPARABLE_FUNCTION: &str = "Comparable";

pub const TO_STRING_FUNCTION: &str = "toString";
pub const HASH_FUNCTION: &str = "hash";
pub const EQUALS_FUNCTION: &str = "equals";

pub const RESET_FUNCTION: &str = "reset";
pub const NEXT_FUNCTION: &str = "next";
pub const CURRENT_FUNCTION: &str = "current";

pub const GET_INDEX_FUNCTION: &str = "getIndex";
pub const SET_INDEX_FUNCTION: &str = "setIndex";

pub const COMPARE_TO_FUNCTION: &str = "compareTo";

pub const INVOKE_FUNCTION: &str = "invoke";

pub fn hulk_pre_defined_types(context: &mut TypeCollectorContext) {
    let object = HulkType::new(OBJECT_TYPE.to_string(), false);
    let string = HulkType::new_with_father(STRING_TYPE.to_string(), object.clone(), false);
    let number = HulkType::new_with_father(NUMBER_TYPE.to_string(), object.clone(), false);
    let boolean = HulkType::new_with_father(BOOLEAN_TYPE.to_string(), object.clone(), false);

    let iterable = HulkType::new(ITERABLE_PROTOCOL.to_string(), true);
    let indexable = HulkType::new(INDEXABLE_PROTOCOL.to_string(), true);
    let comparable = HulkType::new(COMPARABLE_FUNCTION.to_string(), true);

    let to_string = HulkFunction::new(TO_STRING_FUNCTION.to_string(), vec![], Some(string.clone()));
    let hash = HulkFunction::new(HASH_FUNCTION.to_string(), vec![], Some(number.clone()));
    let equals = HulkFunction::new(
        EQUALS_FUNCTION.to_string(),
        vec![("value".to_string(), Some(object.clone()))],
        Some(boolean.clone()),
    );

    let reset = HulkFunction::new(RESET_FUNCTION.to_string(), vec![], Some(object.clone()));
    let next = HulkFunction::new(NEXT_FUNCTION.to_string(), vec![], Some(boolean.clone()));
    let current = HulkFunction::new(CURRENT_FUNCTION.to_string(), vec![], Some(object.clone()));

    let get_index = HulkFunction::new(
        GET_INDEX_FUNCTION.to_string(),
        vec![("value".to_string(), Some(number.clone()))],
        Some(object.clone()),
    );
    let set_index = HulkFunction::new(
        SET_INDEX_FUNCTION.to_string(),
        vec![("value".to_string(), Some(number.clone()))],
        Some(object.clone()),
    );

    let compare_to = HulkFunction::new(
        COMPARE_TO_FUNCTION.to_string(),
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

    HulkType::set_function(&iterable, reset);
    HulkType::set_function(&iterable, next);
    HulkType::set_function(&iterable, current);

    HulkType::set_function(&indexable, get_index);
    HulkType::set_function(&indexable, set_index);

    HulkType::set_function(&comparable, compare_to);
}

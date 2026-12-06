use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    InferenceState, VarCollectorContext,
};
use crate::hulk_semantic_check::semantic_visitor::create_helper::{
    create_function_value, create_iterable,
};
use crate::hulk_semantic_check::semantic_visitor::type_inference::NEW_FUNCTION;

pub const OBJECT_TYPE: &str = "Object";
pub const STRING_TYPE: &str = "String";
pub const NUMBER_TYPE: &str = "Number";
pub const BOOLEAN_TYPE: &str = "Boolean";

pub const RANGE_TYPE: &str = "Range";

pub const ITERABLE_PROTOCOL: &str = "Iterable";
pub const ENUMERABLE_PROTOCOL: &str = "Enumerable";
pub const INDEXABLE_PROTOCOL: &str = "Indexable";

pub const TO_STRING_FUNCTION: &str = "toString";
pub const HASH_FUNCTION: &str = "hash";
pub const EQUALS_FUNCTION: &str = "equals";

pub const NEXT_FUNCTION: &str = "next";
pub const ITER_FUNCTION: &str = "iter";
pub const SIZE_FUNCTION: &str = "size";
pub const CURRENT_FUNCTION: &str = "current";

pub const GET_INDEX_FUNCTION: &str = "getIndex";
pub const SET_INDEX_FUNCTION: &str = "setIndex";

pub const INVOKE_FUNCTION: &str = "invoke";

pub const PRINT_FUNCTION: &str = "print";
pub const SQRT_FUNCTION: &str = "sqrt";
pub const SIN_FUNCTION: &str = "sin";
pub const COS_FUNCTION: &str = "cos";
pub const EXP_FUNCTION: &str = "exp";
pub const LOG_FUNCTION: &str = "log";
pub const RAND_FUNCTION: &str = "rand";
pub const RANGE_FUNCTION: &str = "range";

/// The builtin functions and their number of arguments.
pub const BUILTIN_FUNCTIONS: [(&str, usize); 8] = [
    (PRINT_FUNCTION, 1),
    (SQRT_FUNCTION, 1),
    (SIN_FUNCTION, 1),
    (COS_FUNCTION, 1),
    (EXP_FUNCTION, 1),
    (LOG_FUNCTION, 2),
    (RAND_FUNCTION, 0),
    (RANGE_FUNCTION, 2),
];

pub const PI_CONSTANT: &str = "PI";
pub const E_CONSTANT: &str = "E";

pub fn hulk_pre_defined_types(context: &mut TypeCollectorContext) {
    let object = HulkType::new(OBJECT_TYPE.to_string(), false);
    let string = HulkType::new_with_father(STRING_TYPE.to_string(), object.clone(), false);
    let number = HulkType::new_with_father(NUMBER_TYPE.to_string(), object.clone(), false);
    let boolean = HulkType::new_with_father(BOOLEAN_TYPE.to_string(), object.clone(), false);

    let iterable = HulkType::new(ITERABLE_PROTOCOL.to_string(), true);
    // protocol Enumerable { iter(): Iterable; } (L990)
    let enumerable = HulkType::new(ENUMERABLE_PROTOCOL.to_string(), true);
    let indexable = HulkType::new(INDEXABLE_PROTOCOL.to_string(), true);

    let to_string = HulkFunction::new(TO_STRING_FUNCTION.to_string(), vec![], Some(string.clone()));
    let hash = HulkFunction::new(HASH_FUNCTION.to_string(), vec![], Some(number.clone()));
    let equals = HulkFunction::new(
        EQUALS_FUNCTION.to_string(),
        vec![("value".to_string(), Some(object.clone()))],
        Some(boolean.clone()),
    );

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

    // The number of characters of a string.
    let size = HulkFunction::new(SIZE_FUNCTION.to_string(), vec![], Some(number.clone()));
    HulkType::set_function(&string, size);

    context.set_type(object.clone());
    context.set_type(string);
    context.set_type(number);
    context.set_type(boolean);

    context.set_protocol(iterable.clone());
    context.set_protocol(enumerable.clone());
    HulkType::set_function(
        &enumerable,
        HulkFunction::new(ITER_FUNCTION.to_string(), vec![], Some(iterable.clone())),
    );
    context.set_protocol(indexable.clone());

    HulkType::set_function(&object, to_string);
    HulkType::set_function(&object, hash);
    HulkType::set_function(&object, equals);

    HulkType::set_function(&iterable, next);
    HulkType::set_function(&iterable, current);

    HulkType::set_function(&indexable, get_index);
    HulkType::set_function(&indexable, set_index);

    hulk_pre_defined_range(context);
}

/// The builtin `Range` type, as the specification defines it:
///
/// ```hulk
/// type Range(min: Number, max: Number) {
///     min = min;
///     max = max;
///     current = min - 1;
///     next(): Boolean => (self.current := self.current + 1) < max;
///     current(): Number => self.current;
/// }
/// ```
fn hulk_pre_defined_range(context: &mut TypeCollectorContext) {
    let object = context.get_hulk_type(OBJECT_TYPE).unwrap();
    let number = context.get_hulk_type(NUMBER_TYPE).unwrap();
    let boolean = context.get_hulk_type(BOOLEAN_TYPE).unwrap();

    let range = HulkType::new_with_father(RANGE_TYPE.to_string(), object, false);

    let new_function = HulkFunction::new(
        NEW_FUNCTION.to_string(),
        vec![
            ("min".to_string(), Some(number.clone())),
            ("max".to_string(), Some(number.clone())),
        ],
        Some(range.clone()),
    );
    let new_context = HulkFunction::get_var_context(&new_function);
    for arg in ["min", "max"] {
        VarCollectorContext::set_variable_with_state(
            &new_context,
            arg,
            InferenceState::Equal(number.clone()),
        );
    }
    HulkType::set_new_function(&range, new_function);

    let property_context = HulkType::get_property_context(&range);
    for property in ["min", "max", "current"] {
        VarCollectorContext::declare_variable(
            &property_context,
            property,
            InferenceState::Equal(number.clone()),
        );
    }

    HulkType::set_function(
        &range,
        HulkFunction::new(NEXT_FUNCTION.to_string(), vec![], Some(boolean)),
    );
    HulkType::set_function(
        &range,
        HulkFunction::new(CURRENT_FUNCTION.to_string(), vec![], Some(number.clone())),
    );

    // Range implements Iterable, and Number* (its current() is a Number).
    let iterable = context.get_hulk_type(ITERABLE_PROTOCOL).unwrap();
    HulkType::set_protocol(&range, iterable);
    let number_iterable = create_iterable(context, number);
    HulkType::set_protocol(&range, number_iterable);

    context.set_type(range);
}

pub fn hulk_pre_defined_functions(context: &mut TypeCollectorContext) {
    let object = context.get_hulk_type(OBJECT_TYPE).unwrap();
    let number = context.get_hulk_type(NUMBER_TYPE).unwrap();
    let range = context.get_hulk_type(RANGE_TYPE).unwrap();

    let unary_number = |name: &'static str| {
        (
            name,
            vec![("x", number.clone())],
            number.clone(),
        )
    };

    let functions: Vec<(&str, Vec<(&str, HulkTypeRef)>, HulkTypeRef)> = vec![
        (PRINT_FUNCTION, vec![("value", object.clone())], object.clone()),
        unary_number(SQRT_FUNCTION),
        unary_number(SIN_FUNCTION),
        unary_number(COS_FUNCTION),
        unary_number(EXP_FUNCTION),
        (
            LOG_FUNCTION,
            vec![("base", number.clone()), ("x", number.clone())],
            number.clone(),
        ),
        (RAND_FUNCTION, vec![], number.clone()),
        (
            RANGE_FUNCTION,
            vec![("min", number.clone()), ("max", number.clone())],
            range,
        ),
    ];

    for (name, args, return_type) in functions {
        let args = args
            .into_iter()
            .map(|(arg, t)| (arg.to_string(), Some(t)))
            .collect();
        let f = HulkFunction::new(name.to_string(), args, Some(return_type));

        let var_context = HulkFunction::get_var_context(&f);
        for (arg, type_arg) in HulkFunction::get_args(&f) {
            VarCollectorContext::set_variable_with_state(
                &var_context,
                arg.as_str(),
                InferenceState::Equal(type_arg.unwrap()),
            );
        }

        let value = create_function_value(context, &f);
        VarCollectorContext::set_variable_with_state(
            &context.main_context,
            name,
            InferenceState::Equal(value),
        );

        context.set_function(f);
    }

    for name in [PI_CONSTANT, E_CONSTANT] {
        VarCollectorContext::set_variable_with_state(
            &context.main_context,
            name,
            InferenceState::Equal(number.clone()),
        );
    }
}

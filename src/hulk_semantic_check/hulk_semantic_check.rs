use crate::hulk_ast::{Node, Span};
use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{
    hulk_pre_defined_functions, hulk_pre_defined_types,
};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::sematic_error::SemanticError;
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_visitor::function_collector::FunctionCollector;
use crate::hulk_semantic_check::semantic_visitor::type_collector::TypeCollector;
use crate::hulk_semantic_check::semantic_visitor::type_inference::{TypeInference, NEW_FUNCTION};
use crate::hulk_visitor::NodeVisitor;
use std::collections::HashSet;

pub fn semantic_check(program: &Vec<Node>) -> Result<(), Vec<SemanticError>> {
    main_type(program).map(|_| ())
}

/// Runs the semantic check and returns the name of the inferred type of the
/// main expression, if it could be inferred.
pub fn main_type(program: &Vec<Node>) -> Result<Option<String>, Vec<SemanticError>> {
    let mut context = TypeCollectorContext::new();

    hulk_pre_defined_types(&mut context);
    hulk_pre_defined_functions(&mut context);

    let mut all_errors = Vec::new();

    if let Err(errors) = collect_types(&mut context, program) {
        all_errors.extend(errors);
    }

     if let Err(errors) = collect_functions(&mut context, program) {
         all_errors.extend(errors);
     }

    // Inference assumes well formed declarations, so it only runs without
    // previous errors.
    if !all_errors.is_empty() {
        return Err(all_errors);
    }

    let (main_type, errors) = inference_type(&mut context, program);
    all_errors.extend(errors);

    if all_errors.is_empty() {
        Ok(main_type.map(|t| HulkType::get_name(&t)))
    } else {
        Err(all_errors)
    }
}

fn collect_types(
    context: &mut TypeCollectorContext,
    program: &Vec<Node>,
) -> Result<(), Vec<SemanticError>> {
    let mut visitor = TypeCollector::new(context);

    for node in program {
        visitor.visit_node(node);
    }

    if visitor.errors.is_empty() {
        Ok(())
    } else {
        Err(visitor.errors)
    }
}

fn collect_functions(
    context: &mut TypeCollectorContext,
    program: &Vec<Node>,
) -> Result<(), Vec<SemanticError>> {
    let mut visitor = FunctionCollector::new(context);

    for node in program {
        visitor.visit_node(node);
    }

    let mut errors: Vec<SemanticError> = vec![];

    if !visitor.errors.is_empty() {
        errors.extend(visitor.errors.clone());
    }

    let inherits_constructor = visitor.inherits_constructor.clone();

    let cycles = detect_father_cycle(context);
    for cycle in cycles {
        errors.push(SemanticError::new(
            format!("Detect cycle in Hulk Types:{}", cycle.join(", ")),
            Span::default(),
        ))
    }

    if errors.is_empty() {
        inherit_constructor_args(context, &inherits_constructor);
        context.collect_protocols_in_types();
        Ok(())
    } else {
        Err(errors)
    }
}

fn inference_type(
    context: &mut TypeCollectorContext,
    program: &Vec<Node>,
) -> (Option<HulkTypeRef>, Vec<SemanticError>) {
    let mut visitor = TypeInference::new(context);

    visitor.visit(program);

    (visitor.main_type, visitor.errors)
}

fn detect_father_cycle(context: &mut TypeCollectorContext) -> Vec<Vec<String>> {
    let mut cycles = vec![];

    let mut black: HashSet<String> = HashSet::new();

    for t in &context.get_types() {
        if black.contains(&HulkType::get_name(t)) {
            continue;
        }

        let mut grey: HashSet<String> = HashSet::new();
        HulkType::detect_father_cycle(t, &mut black, &mut grey);

        if grey.len() > 0 {
            cycles.push(grey.iter().cloned().collect());
        }
    }

    for p in &context.get_protocols() {
        if black.contains(&HulkType::get_name(p)) {
            continue;
        }

        let mut grey: HashSet<String> = HashSet::new();
        HulkType::detect_father_cycle(p, &mut black, &mut grey);

        if grey.len() > 0 {
            cycles.push(grey.iter().cloned().collect());
        }
    }

    cycles
}

/// Gives each type in `names` the constructor arguments of its parent. Parents
/// are resolved first, since they can also inherit their arguments.
fn inherit_constructor_args(context: &TypeCollectorContext, names: &Vec<String>) {
    let mut resolved: HashSet<String> = HashSet::new();

    for name in names {
        inherit_constructor_args_of(context, names, name, &mut resolved);
    }
}

fn inherit_constructor_args_of(
    context: &TypeCollectorContext,
    names: &Vec<String>,
    name: &String,
    resolved: &mut HashSet<String>,
) {
    if !resolved.insert(name.clone()) {
        return;
    }

    let current_type = context.get_type(name).unwrap();
    let parent = HulkType::get_parent(&current_type).unwrap();
    let parent_name = HulkType::get_name(&parent);

    if names.contains(&parent_name) {
        inherit_constructor_args_of(context, names, &parent_name, resolved);
    }

    // Predefined types like Object have no constructor to inherit from.
    if let Some(parent_new) = HulkType::get_new_function(&parent) {
        let new_function = HulkFunction::new(
            NEW_FUNCTION.to_string(),
            HulkFunction::get_args(&parent_new),
            Some(current_type.clone()),
        );

        // They are the same arguments, so they share what is inferred of them.
        HulkFunction::set_var_context(&new_function, HulkFunction::get_var_context(&parent_new));
        HulkType::set_new_function(&current_type, new_function);
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::hulk_parser::parse_input;
    use crate::hulk_semantic_check::semantic_context::var_collector_context::{
        VarCollectorContext, VarCollectorContextRef,
    };

    fn context_for(code: &str) -> TypeCollectorContext {
        let program = parse_input(code).expect("parser errors");
        let mut context = TypeCollectorContext::new();

        hulk_pre_defined_types(&mut context);
        hulk_pre_defined_functions(&mut context);
        collect_types(&mut context, &program).expect("type errors");
        collect_functions(&mut context, &program).expect("function errors");
        inference_type(&mut context, &program);

        context
    }

    fn new_args(context: &TypeCollectorContext, name: &str) -> Vec<(String, Option<String>)> {
        let t = context.get_type(name).unwrap();
        let f = HulkType::get_new_function(&t).unwrap();

        HulkFunction::get_args(&f)
            .into_iter()
            .map(|(name, t)| (name, t.map(|t| HulkType::get_name(&t))))
            .collect()
    }

    fn typed(args: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        args.iter()
            .map(|(name, t)| (name.to_string(), Some(t.to_string())))
            .collect()
    }

    fn arg_type(context: &TypeCollectorContext, function: &str, arg: &str) -> Option<String> {
        let f = context.get_function(function).unwrap();

        VarCollectorContext::get_variable(&HulkFunction::get_var_context(&f), arg)
            .unwrap()
            .get_type()
            .map(|t| HulkType::get_name(&t))
    }

    #[test]
    fn inference_updates_the_declaring_scope() {
        let context = context_for("function f(x) => let y = 1 in x + 1; 1;");

        assert_eq!(arg_type(&context, "f", "x"), Some("Number".to_string()));
    }

    #[test]
    fn inference_does_not_declare_variables() {
        let context = context_for("undefinedVar + 1;");

        assert!(VarCollectorContext::get_variable(&context.main_context, "undefinedVar").is_none());
    }

    fn state_type(context: &VarCollectorContextRef, name: &str) -> Option<String> {
        VarCollectorContext::get_variable(context, name)
            .unwrap()
            .get_type()
            .map(|t| HulkType::get_name(&t))
    }

    #[test]
    fn property_is_inferred_from_self_usage() {
        let context = context_for("type A(v) { x = v; inc(): Number => self.x + 1; } 1;");
        let a = context.get_type("A").unwrap();

        assert_eq!(
            state_type(&HulkType::get_property_context(&a), "x"),
            Some("Number".to_string())
        );
    }

    #[test]
    fn method_arguments_are_not_inferred_from_calls() {
        let context = context_for("type A { f(y) => y; } new A().f(1);");
        let a = context.get_type("A").unwrap();
        let f = HulkType::get_function(&a, "f").unwrap();

        assert_eq!(state_type(&HulkFunction::get_var_context(&f), "y"), None);
    }

    #[test]
    fn range_implements_iterable() {
        let mut context = TypeCollectorContext::new();
        hulk_pre_defined_types(&mut context);

        let range = context.get_type("Range").unwrap();
        let iterable = context.get_hulk_type("Iterable").unwrap();
        let number_iterable = context.get_hulk_type("Number*").unwrap();

        // Without collecting protocols structurally.
        assert!(HulkType::has_protocol(&range, "Iterable"));
        assert!(HulkType::is_subtype_of(&range, &iterable));
        assert!(HulkType::is_subtype_of(&range, &number_iterable));
    }

    #[test]
    fn constructor_arguments_in_order() {
        let context = context_for("type Point(x: Number, y: String) { } 1;");

        assert_eq!(
            new_args(&context, "Point"),
            typed(&[("x", "Number"), ("y", "String")])
        );
    }

    #[test]
    fn constructor_arguments_are_inherited() {
        // Children are declared before their parents on purpose.
        let context = context_for(
            "
            type Puppy inherits Dog { }
            type Dog inherits Animal { }
            type Animal(name: String, age: Number) { }
            1;
            ",
        );

        let expected = typed(&[("name", "String"), ("age", "Number")]);

        assert_eq!(new_args(&context, "Dog"), expected);
        assert_eq!(new_args(&context, "Puppy"), expected);
    }

    #[test]
    fn explicit_constructor_arguments_are_not_inherited() {
        let context = context_for(
            "
            type Animal(name: String) { }
            type Dog(age: Number) inherits Animal(\"Rex\") { }
            type Cat inherits Animal(\"Tom\") { }
            1;
            ",
        );

        assert_eq!(new_args(&context, "Dog"), typed(&[("age", "Number")]));
        assert_eq!(new_args(&context, "Cat"), vec![]);
    }

    #[test]
    fn inheriting_from_object_keeps_empty_constructor() {
        let context = context_for("type A inherits Object { } 1;");

        assert_eq!(new_args(&context, "A"), vec![]);
    }

    #[test]
    fn arguments_passed_to_the_parent_are_inferred() {
        let context = context_for(
            "
            type Animal(name: String) { }
            type Dog(n) inherits Animal(n) { }
            1;
            ",
        );

        let dog = context.get_type("Dog").unwrap();
        let f = HulkType::get_new_function(&dog).unwrap();

        assert_eq!(
            state_type(&HulkFunction::get_var_context(&f), "n"),
            Some("String".to_string())
        );
    }
}

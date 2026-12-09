use syntax::ast::{Annotation, BinaryOperator, Expression};
use syntax::build_ast;

fn count_nodes(expression: &Expression) -> usize {
    1 + expression
        .children()
        .into_iter()
        .map(count_nodes)
        .sum::<usize>()
}

fn first_assignment(expression: &Expression) -> Option<&Expression> {
    if matches!(expression, Expression::Assignment { .. }) {
        return Some(expression);
    }
    expression.children().into_iter().find_map(first_assignment)
}

#[test]
fn compound_assignment_stores_only_the_rhs() {
    let result = build_ast("fn f() {\n let mut x = 0\n x += 5\n}", 0);
    assert!(result.errors.is_empty(), "{:?}", result.errors);

    let assignment = result
        .ast
        .iter()
        .find_map(first_assignment)
        .expect("an assignment");
    let Expression::Assignment {
        value,
        compound_operator,
        ..
    } = assignment
    else {
        unreachable!()
    };

    assert_eq!(*compound_operator, Some(BinaryOperator::Addition));
    assert!(
        matches!(value.as_ref(), Expression::Literal { .. }),
        "value should hold only the rhs, not a duplicated `x + 5`: {value:?}"
    );
}

#[test]
fn function_type_annotation_captures_per_param_writability() {
    let result = build_ast("fn run(action: fn(mut Bar, Baz) -> ()) {}", 0);
    assert!(result.errors.is_empty(), "{:?}", result.errors);

    let Some(Expression::Function { params, .. }) = result
        .ast
        .iter()
        .find(|item| matches!(item, Expression::Function { .. }))
    else {
        unreachable!("expected a top-level function")
    };
    let Some(Annotation::Function {
        params: type_params,
        ..
    }) = &params[0].annotation
    else {
        panic!(
            "expected a function-type annotation, got {:?}",
            params[0].annotation
        )
    };

    assert_eq!(
        type_params
            .iter()
            .map(|param| matches!(param, Annotation::Constructor { writable: true, .. }))
            .collect::<Vec<_>>(),
        vec![true, false]
    );
}

#[test]
fn lambda_parameter_can_be_mut() {
    let result = build_ast("fn f() {\n  let g = |mut x: int| x\n  let _ = g\n}", 0);
    assert!(result.errors.is_empty(), "{:?}", result.errors);

    fn find_lambda(expression: &Expression) -> Option<&Expression> {
        if matches!(expression, Expression::Lambda { .. }) {
            return Some(expression);
        }
        expression
            .children()
            .iter()
            .find_map(|child| find_lambda(child))
    }

    let Some(Expression::Lambda { params, .. }) = result.ast.iter().find_map(find_lambda) else {
        unreachable!("expected a lambda")
    };

    assert_eq!(params.len(), 1);
    assert!(
        params[0].is_mutable(),
        "`mut x` lambda parameter should be mutable"
    );
}

#[test]
fn nested_compound_assignments_stay_linear() {
    let depth = 14;
    let source = format!(
        "fn f() {{ {}x{} }}",
        "{".repeat(depth),
        "}.f += 1".repeat(depth),
    );
    let result = build_ast(&source, 0);
    assert!(result.errors.is_empty(), "{:?}", result.errors);

    let nodes: usize = result.ast.iter().map(count_nodes).sum();
    assert!(
        nodes < 20 * depth,
        "nested compound assignments grew super-linearly: {nodes} nodes at depth {depth}",
    );
}

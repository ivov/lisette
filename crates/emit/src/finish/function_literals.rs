use crate::finish::cleanup::drop_unreachable_statements;
use crate::finish::verify::{BodyResult, verify_final_function_body};
use crate::target::ir::bodies::{LoweredBlock, LoweredStatement};
use crate::target::ir::go_expression::{FunctionLiteralLayout, GoParameter};
use crate::target::ir::values::GoExpression;
use crate::target::types::go_type::GoType;

pub(crate) fn returning_function_literal(
    parameters: Vec<GoParameter>,
    result: GoType,
    value: GoExpression,
) -> GoExpression {
    function_literal(
        parameters,
        Some(result),
        LoweredBlock {
            statements: vec![LoweredStatement::Return(vec![value]).into()],
        },
        FunctionLiteralLayout::Inline,
    )
}

pub(crate) fn function_literal(
    parameters: Vec<GoParameter>,
    result: Option<GoType>,
    mut body: LoweredBlock,
    layout: FunctionLiteralLayout,
) -> GoExpression {
    drop_unreachable_statements(&mut body.statements);
    if result.is_some() {
        body.ensure_go_termination();
    }
    if cfg!(debug_assertions) {
        verify_final_function_body(&mut body, BodyResult::of(&result))
            .unwrap_or_else(|error| panic!("{error}"));
    }
    GoExpression::unchecked_function_literal(parameters, result, body, layout)
}

pub(crate) fn immediate_call(
    result: Option<GoType>,
    body: LoweredBlock,
    layout: FunctionLiteralLayout,
) -> GoExpression {
    GoExpression::call(
        function_literal(Vec::new(), result, body, layout),
        Vec::new(),
    )
}

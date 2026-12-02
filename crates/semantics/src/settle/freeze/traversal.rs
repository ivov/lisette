use crate::settle::freeze::FreezeFolder;
use syntax::ast::{
    Expression, FormatStringPart, Literal, Pattern, SelectArm, SequencePatternResolution,
    StructSpread,
};

impl<'a> FreezeFolder<'a> {
    pub fn freeze_items(&mut self, mut items: Vec<Expression>) -> Vec<Expression> {
        for item in &mut items {
            self.freeze_expr(item);
        }
        items
    }

    pub(super) fn freeze_expr(&mut self, expression: &mut Expression) {
        if let Expression::Binary { .. } = expression {
            let mut current = expression;
            loop {
                match current {
                    Expression::Binary {
                        left, right, ty, ..
                    } => {
                        self.freeze_and_normalize_ref_aliases(ty);
                        self.freeze_expr(right.as_mut());
                        current = left.as_mut();
                    }
                    leaf => {
                        self.freeze_expr(leaf);
                        break;
                    }
                }
            }
            return;
        }

        self.freeze_children(expression);
        self.freeze_own_types(expression);
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn freeze_children(&mut self, expression: &mut Expression) {
        match expression {
            Expression::Block { items, .. }
            | Expression::TryBlock { items, .. }
            | Expression::RecoverBlock { items, .. }
            | Expression::Tuple {
                elements: items, ..
            } => {
                for item in items {
                    self.freeze_expr(item);
                }
            }

            Expression::ImplBlock { methods, .. } => {
                for method in methods {
                    self.freeze_expr(method);
                }
            }

            Expression::Call {
                expression,
                args,
                spread,
                ..
            } => {
                self.freeze_expr(expression.as_mut());
                for arg in args {
                    self.freeze_expr(arg);
                }
                if let Some(spread) = spread.as_mut() {
                    self.freeze_expr(spread);
                }
            }

            Expression::If {
                condition,
                consequence,
                alternative,
                ..
            } => {
                self.freeze_expr(condition.as_mut());
                self.freeze_expr(consequence.as_mut());
                if let Some(alternative) = alternative {
                    self.freeze_expr(alternative.as_mut());
                }
            }

            Expression::IfLet {
                scrutinee,
                consequence,
                alternative,
                ..
            } => {
                self.freeze_expr(scrutinee.as_mut());
                self.freeze_expr(consequence.as_mut());
                if let Some(alternative) = alternative.expression_mut() {
                    self.freeze_expr(alternative);
                }
            }

            Expression::Match { subject, arms, .. } => {
                self.freeze_expr(subject.as_mut());
                for arm in arms {
                    self.freeze_pattern(&mut arm.pattern);
                    self.freeze_expr(arm.expression.as_mut());
                    if let Some(guard) = &mut arm.guard {
                        self.freeze_expr(guard.as_mut());
                    }
                }
            }

            Expression::Let { value, mode, .. } => {
                self.freeze_expr(value.as_mut());
                if let Some(else_block) = mode.else_block_mut() {
                    self.freeze_expr(else_block);
                }
            }

            Expression::Return { expression, .. }
            | Expression::Propagate { expression, .. }
            | Expression::Unary { expression, .. }
            | Expression::Paren { expression, .. }
            | Expression::DotAccess { expression, .. }
            | Expression::Reference { expression, .. }
            | Expression::Task { expression, .. }
            | Expression::Defer { expression, .. }
            | Expression::Assert { expression, .. }
            | Expression::Cast { expression, .. } => {
                self.freeze_expr(expression.as_mut());
            }

            Expression::Const { expression, .. } => {
                if let Some(value) = expression.value_mut() {
                    self.freeze_expr(value);
                }
            }

            Expression::IndexedAccess {
                expression, index, ..
            } => {
                self.freeze_expr(expression.as_mut());
                self.freeze_expr(index.as_mut());
            }

            Expression::Assignment { target, value, .. } => {
                self.freeze_expr(target.as_mut());
                self.freeze_expr(value.as_mut());
            }

            Expression::StructCall {
                field_assignments,
                spread,
                ..
            } => {
                for assignment in field_assignments {
                    self.freeze_expr(assignment.value.as_mut());
                }
                if let StructSpread::From(spread) = spread {
                    self.freeze_expr(spread.as_mut());
                }
            }

            Expression::Function { body, .. } => {
                if let Some(body) = body.definition_mut() {
                    self.freeze_expr(body);
                }
            }

            Expression::Lambda { body, .. } | Expression::Loop { body, .. } => {
                self.freeze_expr(body.as_mut());
            }

            Expression::For { iterable, body, .. } => {
                self.freeze_expr(iterable.as_mut());
                self.freeze_expr(body.as_mut());
            }

            Expression::While {
                condition, body, ..
            } => {
                self.freeze_expr(condition.as_mut());
                self.freeze_expr(body.as_mut());
            }

            Expression::WhileLet {
                scrutinee, body, ..
            } => {
                self.freeze_expr(scrutinee.as_mut());
                self.freeze_expr(body.as_mut());
            }

            Expression::Select { arms, .. } => {
                for arm in arms {
                    self.freeze_select_arm(arm);
                }
            }

            Expression::Break {
                value: Some(value), ..
            } => {
                self.freeze_expr(value.as_mut());
            }

            Expression::Range { start, end, .. } => {
                if let Some(start) = start {
                    self.freeze_expr(start.as_mut());
                }
                if let Some(end) = end {
                    self.freeze_expr(end.as_mut());
                }
            }

            Expression::Literal { literal, .. } => match literal {
                Literal::Slice(elements) => {
                    for element in elements {
                        self.freeze_expr(element);
                    }
                }
                Literal::FormatString(parts) => {
                    for part in parts {
                        if let FormatStringPart::Expression(expression) = part {
                            self.freeze_expr(expression.as_mut());
                        }
                    }
                }
                _ => {}
            },

            Expression::Binary { .. }
            | Expression::Interface { .. }
            | Expression::Identifier { .. }
            | Expression::Enum { .. }
            | Expression::Struct { .. }
            | Expression::TypeAlias { .. }
            | Expression::VariableDeclaration { .. }
            | Expression::PackageImport { .. }
            | Expression::Break { value: None, .. }
            | Expression::Continue { .. }
            | Expression::Unit { .. } => {}
        }
    }

    fn freeze_select_arm(&mut self, arm: &mut SelectArm) {
        match arm {
            SelectArm::Receive {
                binding,
                receive_expression,
                body,
            } => {
                self.freeze_pattern(binding);
                self.freeze_expr(receive_expression.as_mut());
                self.freeze_expr(body.as_mut());
            }
            SelectArm::Send {
                send_expression,
                body,
            } => {
                self.freeze_expr(send_expression.as_mut());
                self.freeze_expr(body.as_mut());
            }
            SelectArm::MatchReceive {
                receive_expression,
                arms,
            } => {
                self.freeze_expr(receive_expression.as_mut());
                for arm in arms {
                    self.freeze_pattern(&mut arm.pattern);
                    self.freeze_expr(arm.expression.as_mut());
                    if let Some(guard) = &mut arm.guard {
                        self.freeze_expr(guard.as_mut());
                    }
                }
            }
            SelectArm::WildCard { body, .. } => {
                self.freeze_expr(body.as_mut());
            }
        }
    }

    pub(super) fn freeze_pattern(&self, pattern: &mut Pattern) {
        match pattern {
            Pattern::Literal { ty, .. } | Pattern::Unit { ty, .. } => self.freeze_ty(ty),
            Pattern::EnumVariant { ty, fields, .. } => {
                self.freeze_ty(ty);
                for f in fields {
                    self.freeze_pattern(f);
                }
            }
            Pattern::Struct { ty, fields, .. } => {
                self.freeze_ty(ty);
                for f in fields {
                    self.freeze_pattern(&mut f.value);
                }
            }
            Pattern::Slice {
                prefix, resolution, ..
            } => {
                for p in prefix {
                    self.freeze_pattern(p);
                }
                match resolution {
                    SequencePatternResolution::Slice { element_type }
                    | SequencePatternResolution::Array { element_type, .. } => {
                        self.freeze_ty(element_type);
                    }
                    SequencePatternResolution::Unresolved => {}
                }
            }
            Pattern::Tuple { elements, .. } => {
                for e in elements {
                    self.freeze_pattern(e);
                }
            }
            Pattern::Or { patterns, .. } => {
                for p in patterns {
                    self.freeze_pattern(p);
                }
            }
            Pattern::AsBinding { pattern, .. } => self.freeze_pattern(pattern),
            Pattern::WildCard { .. } | Pattern::Identifier { .. } => {}
        }
    }
}

use crate::settle::freeze::FreezeFolder;
use syntax::ast::{Expression, Pattern, SelectArm, SequencePatternResolution};

impl<'a> FreezeFolder<'a> {
    pub(crate) fn freeze_items(&mut self, mut items: Vec<Expression>) -> Vec<Expression> {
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

    fn freeze_children(&mut self, expression: &mut Expression) {
        match expression {
            Expression::Match { arms, .. } => {
                for arm in arms {
                    self.freeze_pattern(&mut arm.pattern);
                }
            }
            Expression::Select { arms, .. } => {
                for arm in arms {
                    match arm {
                        SelectArm::Receive { binding, .. } => self.freeze_pattern(binding),
                        SelectArm::MatchReceive { arms, .. } => arms
                            .iter_mut()
                            .for_each(|arm| self.freeze_pattern(&mut arm.pattern)),
                        SelectArm::Send { .. } | SelectArm::WildCard { .. } => {}
                    }
                }
            }
            _ => {}
        }
        expression.for_each_child_mut(|child| self.freeze_expr(child));
    }

    pub(super) fn freeze_pattern(&self, pattern: &mut Pattern) {
        match pattern {
            Pattern::Literal { ty, .. }
            | Pattern::Unit { ty, .. }
            | Pattern::WildCard { ty, .. } => self.freeze_ty(ty),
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
            Pattern::Identifier { .. } => {}
        }
    }
}

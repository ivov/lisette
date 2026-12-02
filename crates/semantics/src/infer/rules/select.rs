use syntax::ast::{Pattern, Span};
use syntax::types::unqualified_name;

use crate::infer::core::context::InferCtx;
use syntax::ast::MatchArm;
use syntax::ast::SelectArm;

impl InferCtx<'_> {
    pub(crate) fn check_select_match_arms(&mut self, match_arms: &[MatchArm], receive_span: Span) {
        let (Some(first_arm), Some(last_arm)) = (match_arms.first(), match_arms.last()) else {
            self.sink
                .push(diagnostics::infer::select_match_missing_arms(receive_span));
            return;
        };

        let mut some_arm_span: Option<Span> = None;
        let mut none_arm_span: Option<Span> = None;

        for arm in match_arms {
            self.check_select_arm_guard(arm);
            let span = arm.pattern.get_span();
            match self.select_arm_pattern(arm) {
                Pattern::EnumVariant {
                    identifier, fields, ..
                } if unqualified_name(identifier) == "Some" && fields.len() == 1 => {
                    self.record_select_arm(
                        &mut some_arm_span,
                        span,
                        diagnostics::infer::select_match_duplicate_some_arm,
                    );
                }
                Pattern::EnumVariant {
                    identifier, fields, ..
                } if unqualified_name(identifier) == "None" && fields.is_empty() => {
                    self.record_select_arm(
                        &mut none_arm_span,
                        span,
                        diagnostics::infer::select_match_duplicate_none_arm,
                    );
                }
                _ => {
                    self.sink
                        .push(diagnostics::infer::select_match_invalid_pattern(span));
                }
            }
        }

        if some_arm_span.is_none() {
            let span = first_arm.pattern.get_span();
            self.sink
                .push(diagnostics::infer::select_match_missing_some_arm(span));
        }
        if none_arm_span.is_none() {
            let span = last_arm.pattern.get_span();
            self.sink
                .push(diagnostics::infer::select_match_missing_none_arm(span));
        }
    }

    fn check_select_arm_guard(&mut self, arm: &MatchArm) {
        let Some(guard) = &arm.guard else {
            return;
        };
        let guard_span = guard.get_span();
        let full_span = Span::new(
            guard_span.file_id,
            guard_span.byte_offset.saturating_sub(3),
            guard_span.byte_length + 3,
        );
        self.sink
            .push(diagnostics::infer::select_match_guard_not_allowed(
                full_span,
            ));
    }

    fn select_arm_pattern<'arm>(&mut self, arm: &'arm MatchArm) -> &'arm Pattern {
        let Pattern::AsBinding {
            pattern: inner,
            span,
            ..
        } = &arm.pattern
        else {
            return &arm.pattern;
        };
        if let Pattern::EnumVariant { identifier, .. } = inner.as_ref()
            && unqualified_name(identifier) == "Some"
        {
            self.sink
                .push(diagnostics::infer::select_some_as_binding_not_supported(
                    *span,
                ));
        }
        inner.as_ref()
    }

    fn record_select_arm(
        &mut self,
        first: &mut Option<Span>,
        span: Span,
        duplicate: fn(Span) -> diagnostics::LisetteDiagnostic,
    ) {
        if first.is_some() {
            self.sink.push(duplicate(span));
        } else {
            *first = Some(span);
        }
    }

    pub(crate) fn check_multiple_select_receives(&mut self, arms: &[SelectArm]) {
        use SelectArm;

        let mut first_receive_span: Option<Span> = None;

        for arm in arms {
            let SelectArm::Receive { binding, .. } = arm else {
                continue;
            };
            let inner = match binding.as_ref() {
                Pattern::AsBinding { pattern, .. } => pattern.as_ref(),
                p => p,
            };
            let Pattern::EnumVariant {
                identifier, fields, ..
            } = inner
            else {
                continue;
            };
            let variant_name = unqualified_name(identifier);
            if variant_name == "Some" && fields.len() == 1 {
                if let Some(first_span) = first_receive_span {
                    self.sink.push(diagnostics::infer::multiple_select_receives(
                        first_span,
                        binding.get_span(),
                    ));
                    return;
                } else {
                    first_receive_span = Some(binding.get_span());
                }
            }
        }
    }

    pub(crate) fn check_duplicate_select_defaults(&mut self, arms: &[SelectArm]) {
        use SelectArm;

        let mut first_default_span: Option<Span> = None;

        for arm in arms {
            if let SelectArm::WildCard { body, .. } = arm {
                if let Some(first_span) = first_default_span {
                    self.sink.push(diagnostics::infer::duplicate_select_default(
                        first_span,
                        body.get_span(),
                    ));
                    return;
                } else {
                    first_default_span = Some(body.get_span());
                }
            }
        }
    }
}

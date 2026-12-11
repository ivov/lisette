use crate::Planner;
use crate::lookup::facts::queries::first_type_argument;
use crate::lowering::abi::slot_conversion::{SlotConversion, SlotTarget};
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::Statement;
use crate::target::ir::go_expression::GoLiteral;
use crate::target::ir::go_expression::{CompositeLayout, GoBinaryOperator};
use crate::target::ir::values::{CaptureBoundary, ConstantKind, GoExpression, Stability};
use crate::target::names::go_name::GeneratedPackage;
use crate::target::types::go_type::GoType;
use std::fmt::Write;
use std::iter::Peekable;
use std::mem::take;
use std::str::Chars;
use syntax::ast::{Expression, FormatStringPart, Literal};
use syntax::display_form::{DisplayForm, UNIT_DISPLAY};
use syntax::program::Definition;
use syntax::types::{SimpleKind, Type, TypeKind};

impl Planner<'_> {
    pub(super) fn plan_literal(&mut self, literal: &Literal, ty: &Type) -> ValuePlan {
        let (value, kind) = match literal {
            Literal::Integer { value, text } => (integer_literal(*value, text), ConstantKind::Int),
            Literal::Float { value, text } => {
                let rendered = match text {
                    Some(t) => t.clone(),
                    None => {
                        let s = value.to_string();
                        if s.contains('.') || s.contains('e') || s.contains('E') {
                            s
                        } else {
                            format!("{}.0", s)
                        }
                    }
                };

                (GoLiteral::Token(rendered), ConstantKind::Float)
            }
            Literal::Imaginary(coefficient) => {
                let rendered = if *coefficient == coefficient.trunc() && coefficient.abs() < 1e15 {
                    format!("{}i", *coefficient as i64)
                } else {
                    format!("{}i", coefficient)
                };
                (GoLiteral::Token(rendered), ConstantKind::Complex)
            }
            Literal::Boolean(b) => (GoLiteral::Bool(*b), ConstantKind::Bool),
            Literal::String { value, raw: false } => (
                GoLiteral::Token(format!("\"{}\"", convert_escape_sequences(value))),
                ConstantKind::String,
            ),
            Literal::String { value, raw: true } => (
                GoLiteral::Token(raw_string_literal(value)),
                ConstantKind::String,
            ),
            Literal::Char(c) => (
                GoLiteral::Token(format!("'{}'", convert_escape_sequences(c))),
                ConstantKind::Rune,
            ),
            Literal::FormatString(parts) => return self.plan_format_string(parts),
            Literal::Slice(elements) => return self.plan_slice_literal(elements, ty),
        };

        ValuePlan::constant(value, kind)
    }

    fn plan_slice_literal(&mut self, elements: &[Expression], ty: &Type) -> ValuePlan {
        let element_lisette_ty = if let TypeKind::Array { element, .. } = ty.kind() {
            element.as_ref().clone()
        } else {
            first_type_argument(ty).expect("Slice type must have element type")
        };

        let element_ty = self.queries().go_type(&element_lisette_ty);
        let go_type = self.queries().go_type(ty);
        if elements.is_empty() {
            return ValuePlan::computed(Vec::new(), GoExpression::empty_composite(go_type));
        }

        let (function_target, origin) = self.facts.function_slot(&element_lisette_ty, None);
        let (operands, conversions): (Vec<ValuePlan>, Vec<SlotConversion>) = elements
            .iter()
            .map(|e| {
                self.plan_into_slot_deferred(
                    e,
                    ExpressionContext::value().with_function_slot(&function_target, origin),
                    SlotTarget::Layout(&element_lisette_ty),
                )
            })
            .unzip();

        let sequenced = self.sequence_values(operands, CaptureBoundary::SiblingSequence, "v");
        let stability = sequenced.stability;
        let mut setup = sequenced.setup;

        let mut wrapped = Vec::with_capacity(sequenced.values.len());
        for (conversion, value) in conversions.into_iter().zip(sequenced.values) {
            let is_whole_literal = conversion.is_identity() && value.is_composite_literal();
            let coerced = conversion.apply(self, &mut setup, value);
            wrapped.push((
                None,
                if is_whole_literal {
                    coerced.elide_composite_type(&element_ty)
                } else {
                    coerced
                },
            ));
        }

        let value = GoExpression::composite(Some(go_type), wrapped, CompositeLayout::ByWidth)
            .position_elements(|index, _| self.facts.source_position(&elements[index].get_span()));
        ValuePlan::new(setup, value, stability)
    }

    fn plan_format_string(&mut self, parts: &[FormatStringPart]) -> ValuePlan {
        let concatenates = format_string_concatenates(parts, self.facts.type_query_lookup());
        if concatenates && let [FormatStringPart::Expression(expression)] = parts {
            return self.plan_format_operand(expression);
        }
        let operands: Vec<ValuePlan> = parts
            .iter()
            .filter_map(|p| {
                if let FormatStringPart::Expression(e) = p {
                    Some(self.plan_format_operand(e))
                } else {
                    None
                }
            })
            .collect();

        let sequenced = self.sequence_values(operands, CaptureBoundary::SiblingSequence, "fmtarg");
        let values = sequenced.values.into_iter();
        if concatenates {
            let concatenation =
                concatenated_format_string(parts, values, self.facts.type_query_lookup());
            return ValuePlan::new(sequenced.setup, concatenation, sequenced.stability);
        }
        sprint_value(
            parts,
            values,
            sequenced.setup,
            self.facts.type_query_lookup(),
        )
    }

    pub(in crate::lowering) fn plan_format_operand(&mut self, operand: &Expression) -> ValuePlan {
        if DisplayForm::of(&operand.get_type(), self.facts.type_query_lookup()) != DisplayForm::Unit
        {
            return self.plan_composite_value(operand, ExpressionContext::value());
        }
        let setup = self.lower_discard_value(operand);
        ValuePlan::new(
            setup,
            string_constant(UNIT_DISPLAY.to_string()),
            Stability::Fixed,
        )
    }

    pub(in crate::lowering) fn unit_value(
        &self,
        source: Option<&Expression>,
        slot: Option<&Type>,
    ) -> GoExpression {
        if let Some(slot) = slot
            && !self.queries().slot_holds_unit(slot)
        {
            panic!("internal error: a unit value reached a slot of type `{slot}`");
        }
        if let Some(source) = source {
            self.record_converted_value(source);
        }
        GoExpression::unit()
    }
}

fn concatenated_format_string<'d>(
    parts: &[FormatStringPart],
    mut values: impl Iterator<Item = GoExpression>,
    lookup: impl Copy + Fn(&str) -> Option<&'d Definition>,
) -> GoExpression {
    let mut pieces: Vec<GoExpression> = Vec::with_capacity(parts.len());
    let mut text = String::new();
    for part in parts {
        match part {
            FormatStringPart::Text(part_text) => {
                let unescaped = part_text.replace("{{", "{").replace("}}", "}");
                text.push_str(&convert_escape_sequences(&unescaped));
            }
            FormatStringPart::Expression(expression) => {
                let value = values
                    .next()
                    .expect("sequenced count matches expression parts");
                if DisplayForm::of(&expression.get_type(), lookup) == DisplayForm::Unit {
                    text.push_str(UNIT_DISPLAY);
                    continue;
                }
                if !text.is_empty() {
                    pieces.push(string_constant(take(&mut text)));
                }
                pieces.push(value);
            }
        }
    }
    if !text.is_empty() {
        pieces.push(string_constant(text));
    }
    let mut pieces = pieces.into_iter();
    let first = pieces.next().expect("an interpolated f-string has a piece");
    pieces.fold(first, |left, right| {
        GoExpression::binary(left, GoBinaryOperator::Addition, right)
    })
}

fn sprint_value<'d>(
    parts: &[FormatStringPart],
    values: impl Iterator<Item = GoExpression>,
    setup: Vec<Statement>,
    lookup: impl Copy + Fn(&str) -> Option<&'d Definition>,
) -> ValuePlan {
    let has_interpolation = parts
        .iter()
        .any(|p| matches!(p, FormatStringPart::Expression(_)));
    let (format_string, args) = sprintf_pieces(
        parts,
        values,
        if has_interpolation {
            PercentSigns::Escape
        } else {
            PercentSigns::Literal
        },
        lookup,
    );

    if args.is_empty() {
        return ValuePlan::computed(setup, GoExpression::token(format!("\"{}\"", format_string)));
    }

    if !format_string_lowers_to_sprintf(parts, lookup) {
        let (package, function) = match parts {
            [FormatStringPart::Expression(solo)] if solo.get_type().is_simple(SimpleKind::Int) => {
                (GeneratedPackage::Strconv, "Itoa")
            }
            _ => (GeneratedPackage::Fmt, "Sprint"),
        };
        return ValuePlan::plain_call(
            setup,
            GoExpression::call(GoExpression::generated(package, function), args),
        );
    }
    let mut arguments = vec![GoExpression::token(format!("\"{}\"", format_string))];
    arguments.extend(args);
    ValuePlan::plain_call(
        setup,
        GoExpression::call(
            GoExpression::generated(GeneratedPackage::Fmt, "Sprintf"),
            arguments,
        ),
    )
}

fn string_constant(text: String) -> GoExpression {
    GoExpression::constant(
        GoLiteral::Token(format!("\"{text}\"")),
        ConstantKind::String,
    )
}

pub(in crate::lowering) fn raw_string_literal(value: &str) -> String {
    if !value.contains('`') && !value.contains('\r') {
        format!("`{}`", value)
    } else {
        let escaped = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\r', "\\r")
            .replace('\n', "\\n");
        format!("\"{}\"", escaped)
    }
}

pub(in crate::lowering) fn convert_escape_sequences(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => convert_escape(&mut chars, &mut result),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            _ => result.push(c),
        }
    }
    result
}

fn convert_escape(chars: &mut Peekable<Chars<'_>>, result: &mut String) {
    match chars.peek().copied() {
        Some('\\') => {
            chars.next();
            result.push_str("\\\\");
        }
        Some('0'..='7') => write_octal_escape(chars, result),
        Some('u') if starts_unicode_escape(chars) => write_unicode_escape(chars, result),
        _ => result.push('\\'),
    }
}

fn write_octal_escape(chars: &mut Peekable<Chars<'_>>, result: &mut String) {
    let mut value: u16 = 0;
    for _ in 0..3 {
        let Some(&digit @ '0'..='7') = chars.peek() else {
            break;
        };
        value = value * 8 + (digit as u16 - b'0' as u16);
        chars.next();
    }
    write!(result, "\\x{:02x}", value).unwrap();
}

fn starts_unicode_escape(chars: &Peekable<Chars<'_>>) -> bool {
    let mut lookahead = chars.clone();
    lookahead.next();
    lookahead.peek() == Some(&'{')
}

fn write_unicode_escape(chars: &mut Peekable<Chars<'_>>, result: &mut String) {
    chars.next();
    chars.next();
    let hex: String = chars.by_ref().take_while(|&c| c != '}').collect();
    let codepoint = u32::from_str_radix(&hex, 16).unwrap_or_else(|error| {
        panic!("internal error: `\\u{{{hex}}}` is not a code point: {error}")
    });
    if codepoint <= 0xFFFF {
        write!(result, "\\u{:04X}", codepoint).unwrap();
    } else {
        write!(result, "\\U{:08X}", codepoint).unwrap();
    }
}

pub(in crate::lowering) fn integer_literal(value: u64, text: &Option<String>) -> GoLiteral {
    match text {
        Some(original) if *original != value.to_string() => GoLiteral::Token(original.clone()),
        _ => GoLiteral::Int(i128::from(value)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::lowering) enum PercentSigns {
    Escape,
    Literal,
}

pub(in crate::lowering) fn sprintf_pieces<'d>(
    parts: &[FormatStringPart],
    values: impl IntoIterator<Item = GoExpression>,
    percent_signs: PercentSigns,
    lookup: impl Copy + Fn(&str) -> Option<&'d Definition>,
) -> (String, Vec<GoExpression>) {
    let mut values = values.into_iter();
    let mut format_string = String::new();
    let mut args = Vec::new();
    for part in parts {
        match part {
            FormatStringPart::Text(text) => {
                let unescaped = text.replace("{{", "{").replace("}}", "}");
                let unescaped = convert_escape_sequences(&unescaped);
                if percent_signs == PercentSigns::Escape {
                    format_string.push_str(&unescaped.replace('%', "%%"));
                } else {
                    format_string.push_str(&unescaped);
                }
            }
            FormatStringPart::Expression(expression) => {
                let value = values
                    .next()
                    .expect("sequenced count matches expression parts");
                let form = DisplayForm::of(&expression.get_type(), lookup);
                format_string.push_str(form.interpolation_verb());
                if form != DisplayForm::Unit {
                    args.push(value);
                }
            }
        }
    }
    (format_string, args)
}

fn format_string_concatenates<'d>(
    parts: &[FormatStringPart],
    lookup: impl Copy + Fn(&str) -> Option<&'d Definition>,
) -> bool {
    let mut operands = parts
        .iter()
        .filter_map(|part| match part {
            FormatStringPart::Expression(expression) => Some(expression),
            FormatStringPart::Text(_) => None,
        })
        .peekable();

    operands.peek().is_some()
        && operands.all(|expression| {
            matches!(
                DisplayForm::of(&expression.get_type(), lookup),
                DisplayForm::Unit | DisplayForm::String
            )
        })
}

pub(in crate::lowering) fn format_string_lowers_to_sprintf<'d>(
    parts: &[FormatStringPart],
    lookup: impl Copy + Fn(&str) -> Option<&'d Definition>,
) -> bool {
    let has_interpolation = parts
        .iter()
        .any(|p| matches!(p, FormatStringPart::Expression(_)));
    if !has_interpolation || format_string_concatenates(parts, lookup) {
        return false;
    }
    let [FormatStringPart::Expression(solo)] = parts else {
        return true;
    };
    DisplayForm::of(&solo.get_type(), lookup) == DisplayForm::Char
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn constant_needs_go_type(
        &self,
        constant: Option<ConstantKind>,
        slot_ty: &Type,
    ) -> Option<GoType> {
        let kind = constant?;
        if self.facts.is_interface(slot_ty) || slot_ty.is_unknown() {
            return None;
        }
        let peeled = self.plain_literal_go_type(slot_ty)?;
        if kind.is_default_go_type(&peeled) {
            return None;
        }
        Some(self.go_type(slot_ty))
    }

    pub(in crate::lowering) fn typed_constant(
        &self,
        value: GoExpression,
        slot_ty: &Type,
    ) -> GoExpression {
        match self.constant_needs_go_type(value.constant_kind(), slot_ty) {
            Some(go_type) => GoExpression::conversion(go_type, value),
            None => value,
        }
    }

    fn slot_holds_unit(&self, slot: &Type) -> bool {
        slot.is_unit()
            || self.facts.is_interface(slot)
            || slot.is_unknown()
            || matches!(
                slot.kind(),
                TypeKind::Parameter(_)
                    | TypeKind::Var { .. }
                    | TypeKind::Uninferred
                    | TypeKind::Error(_)
                    | TypeKind::ReceiverPlaceholder
            )
    }
}

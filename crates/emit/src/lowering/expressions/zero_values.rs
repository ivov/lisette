use crate::Planner;
use crate::finish::function_literals::immediate_call;
use crate::lookup::facts::emit_facts::NominalZero;
use crate::lookup::facts::member_slot::MemberSlot;
use crate::lookup::facts::value_layout::ValueLayout;
use crate::lowering::control_flow::propagation::plain_return;
use crate::lowering::planner::queries::PlannerQueries;
use crate::target::ir::bodies::{
    LoopHeader, LoopKind, LoopPlan, LoweredBlock, LoweredStatement, assign, declare, define,
};
use crate::target::ir::go_expression::FunctionLiteralLayout;
use crate::target::ir::go_expression::{CompositeLayout, GoLiteral};
use crate::target::ir::prelude::option_variant;
use crate::target::ir::values::{ConstantKind, GoExpression};
use crate::target::names::go_name;
use crate::target::names::go_name::GeneratedPackage;
use crate::target::names::go_name::GoExport;
use crate::target::types::enum_layout::EnumForm;
use crate::target::types::go_type::GoType;
use syntax::package_id::is_go_import;
use syntax::program::GoOptionRepresentation;
use syntax::program::SlotOrigin;
use syntax::program::{AliasKind, DefinitionBody, FieldSelection};
use syntax::types::{CompoundKind, SimpleKind, Symbol, Type, TypeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::lowering) enum ZeroSpelling {
    Explicit,
    OmitGoZero,
}

impl Planner<'_> {
    fn go_newtype_zero(&mut self, go_ty: GoType, underlying: &Type) -> Option<GoExpression> {
        let layout = self.facts.value_layout(underlying, SlotOrigin::Lisette);
        match layout.underlying() {
            ValueLayout::Map { .. } | ValueLayout::Array { .. } => {
                Some(GoExpression::empty_composite(go_ty))
            }
            ValueLayout::Slice { .. } => Some(GoExpression::conversion(go_ty, GoExpression::nil())),
            ValueLayout::Plain(simple) if matches!(simple.kind(), TypeKind::Simple(_)) => {
                let inner = self.lisette_zero(simple);
                Some(GoExpression::conversion(go_ty, inner))
            }
            ValueLayout::Plain(nominal)
                if let TypeKind::Nominal { id, .. } = nominal.kind()
                    && is_go_import(id.as_str())
                    && {
                        let definition = self.facts.definition(id);
                        definition.newtype_field().is_some()
                            || matches!(definition.body, DefinitionBody::Struct { .. })
                    } =>
            {
                let inner = self.lisette_zero(nominal);
                Some(GoExpression::conversion(go_ty, inner))
            }
            ValueLayout::Plain(_)
            | ValueLayout::Fallible { .. }
            | ValueLayout::Option { .. }
            | ValueLayout::Reference { .. }
            | ValueLayout::Function { .. }
            | ValueLayout::Tuple { .. }
            | ValueLayout::Named { .. } => None,
        }
    }

    pub(in crate::lowering) fn lisette_zero_expression(
        &mut self,
        ty: &Type,
        spelling: ZeroSpelling,
    ) -> Option<GoExpression> {
        if spelling == ZeroSpelling::OmitGoZero && self.facts.go_zero_is_lisette_zero(ty) {
            return None;
        }
        Some(self.lisette_zero(ty))
    }

    pub(in crate::lowering) fn lisette_zero(&mut self, ty: &Type) -> GoExpression {
        let layout = self.facts.value_layout(ty, SlotOrigin::Lisette);
        match (ty.kind(), &layout) {
            (TypeKind::Simple(kind), _) => match kind {
                SimpleKind::Bool => {
                    GoExpression::constant(GoLiteral::Bool(false), ConstantKind::Bool)
                }
                SimpleKind::String => GoExpression::constant(
                    GoLiteral::Token("\"\"".to_string()),
                    ConstantKind::String,
                ),
                SimpleKind::Unit => self.unit_value(None, None),
                SimpleKind::Int
                | SimpleKind::Int8
                | SimpleKind::Int16
                | SimpleKind::Int32
                | SimpleKind::Int64
                | SimpleKind::Uint
                | SimpleKind::Uint8
                | SimpleKind::Uint16
                | SimpleKind::Uint32
                | SimpleKind::Uint64
                | SimpleKind::Uintptr
                | SimpleKind::Float32
                | SimpleKind::Float64
                | SimpleKind::Complex64
                | SimpleKind::Complex128 => {
                    GoExpression::constant(GoLiteral::Int(0), ConstantKind::Int)
                }
            },
            (
                TypeKind::Compound {
                    kind: CompoundKind::Slice | CompoundKind::EnumeratedSlice,
                    ..
                },
                ValueLayout::Slice { element, .. },
            ) => {
                let element = element.go_type(&self.queries());
                let go_type = GoType::slice_of(&element);
                GoExpression::conversion(go_type, GoExpression::nil())
            }
            (
                TypeKind::Compound {
                    kind: CompoundKind::Map,
                    ..
                },
                ValueLayout::Map { key, value, .. },
            ) => {
                let key = key.go_type(&self.queries());
                let value = value.go_type(&self.queries());
                GoExpression::empty_composite(GoType::map_of(&key, &value))
            }
            (TypeKind::Nominal { id, .. }, _) => self.lisette_zero_nominal(ty, id),
            (TypeKind::Tuple(slots), ValueLayout::Tuple { elements, .. }) => {
                let parts: Vec<GoExpression> = elements
                    .iter()
                    .map(|element| self.lisette_zero(element.logical_type()))
                    .collect();
                let callee = self.queries().make_tuple_callee(slots, parts.len());
                GoExpression::pure_call(callee, parts)
            }
            (
                TypeKind::Array { .. },
                ValueLayout::Array {
                    length, element, ..
                },
            ) => self.array_zero(*length, element.logical_type()),
            (TypeKind::Parameter(name), _) => {
                let go_name = self.names.generic_go_name(name);
                GoExpression::new_zero(GoType::new(go_name.to_string()))
            }
            _ => GoExpression::empty_composite(self.queries().go_type(ty)),
        }
    }

    fn lisette_zero_nominal(&mut self, ty: &Type, id: &Symbol) -> GoExpression {
        match self.facts.nominal_zero(ty) {
            NominalZero::OptionNone { payload } => {
                let payload = payload.expect("internal error: an Option has one type argument");
                let inner = self.queries().go_type(&payload);
                GoExpression::call(
                    GoExpression::instantiation(
                        GoExpression::generated(
                            GeneratedPackage::Prelude,
                            option_variant("None").constructor,
                        ),
                        Some(GoType::type_argument(&inner)),
                    ),
                    Vec::new(),
                )
            }
            NominalZero::GoZero => self.go_zero(ty),
            NominalZero::Newtype(underlying) => {
                let go_ty = self.queries().go_type(ty);
                if is_go_import(id) {
                    return self
                        .go_newtype_zero(go_ty.clone(), &underlying)
                        .unwrap_or_else(|| GoExpression::new_zero(go_ty));
                }
                let inner = self.lisette_zero(&underlying);
                GoExpression::conversion(go_ty, inner)
            }
            NominalZero::GoImported => self.queries().go_imported_zero(ty, id),
            NominalZero::Struct(fields) => self.lisette_struct_zero(ty, fields),
            NominalZero::LisetteEnum => self.enum_zero(id, self.queries().go_type(ty)),
            NominalZero::Opaque => GoExpression::empty_composite(self.queries().go_type(ty)),
        }
    }

    fn lisette_struct_zero(
        &mut self,
        ty: &Type,
        fields: Vec<(ecow::EcoString, FieldSelection)>,
    ) -> GoExpression {
        let is_tuple = self.facts.is_tuple_struct_type(ty);
        let field_spelling = if is_tuple {
            ZeroSpelling::Explicit
        } else {
            ZeroSpelling::OmitGoZero
        };
        let pairs: Vec<(String, GoExpression)> = fields
            .into_iter()
            .enumerate()
            .map(|(index, (name, selection))| (index, name, selection.field_ty()))
            .filter_map(|(index, name, field_ty)| {
                let zero = self.lisette_zero_expression(&field_ty, field_spelling)?;
                let go_name = if is_tuple {
                    go_name::tuple_struct_field(index)
                } else {
                    self.facts
                        .struct_field_go_name(ty, &name, GoExport::Unexported)
                };

                Some((go_name, zero))
            })
            .collect();

        GoExpression::struct_literal(self.queries().go_type(ty), pairs, CompositeLayout::ByWidth)
    }

    fn array_zero(&mut self, len: u64, element: &Type) -> GoExpression {
        let element_go = self.queries().go_type(element);
        let array_type = GoType::array_of(len, &element_go);
        if len == 0 || self.facts.go_zero_is_lisette_zero(element) {
            return GoExpression::empty_composite(array_type);
        }
        self.zero_filled(array_type, element, None)
    }

    pub(in crate::lowering) fn zero_filled(
        &mut self,
        container_type: GoType,
        element: &Type,
        make_length: Option<GoExpression>,
    ) -> GoExpression {
        let zero = self.lisette_zero(element);
        let hint = if make_length.is_some() { "s" } else { "arr" };
        let container_name = self.scope.new_unreserved_local(hint, self.names);
        let index_name = self.scope.new_unreserved_local("i", self.names);
        let container = || GoExpression::identifier(container_name.clone());
        let index = || GoExpression::identifier(index_name.clone());
        let initial = match make_length {
            Some(length) => define(
                container_name.clone(),
                GoExpression::call(
                    GoExpression::external_name("make".to_string()),
                    vec![GoExpression::type_name(container_type.clone()), length],
                ),
            ),
            None => declare(container_name.clone(), container_type.clone()),
        };

        immediate_call(
            Some(container_type),
            LoweredBlock {
                statements: vec![
                    initial,
                    LoweredStatement::Loop(LoopPlan {
                        kind: LoopKind::Generated { label: None },
                        header: LoopHeader::Range {
                            key: Some(index_name.clone()),
                            value: None,
                            iterable: container(),
                        },
                        body: LoweredBlock {
                            statements: vec![assign(
                                GoExpression::index(container(), index()),
                                zero,
                            )],
                        },
                    })
                    .into(),
                    plain_return(container()),
                ],
            },
            FunctionLiteralLayout::MultiLine,
        )
    }

    fn enum_zero(&self, id: &Symbol, go_ty: GoType) -> GoExpression {
        if self.facts.enum_form(id) == EnumForm::Struct {
            return GoExpression::empty_composite(go_ty);
        }
        match self.facts.definition(id).body.zero_variant() {
            Some(variant) => self.queries().resolve_variant(&variant.name, id),
            None => GoExpression::conversion(go_ty, GoExpression::integer(0)),
        }
    }

    pub(in crate::lowering) fn go_zero(&self, ty: &Type) -> GoExpression {
        self.go_zero_of_layout(&self.facts.value_layout(ty, SlotOrigin::Lisette))
    }

    fn go_simple_zero(&self, kind: SimpleKind, go_ty: GoType) -> GoExpression {
        let constant = |literal: GoLiteral, kind| GoExpression::constant(literal, kind);
        match kind {
            SimpleKind::Int
            | SimpleKind::Int8
            | SimpleKind::Int16
            | SimpleKind::Int32
            | SimpleKind::Int64
            | SimpleKind::Uint
            | SimpleKind::Uint8
            | SimpleKind::Uint16
            | SimpleKind::Uint32
            | SimpleKind::Uint64
            | SimpleKind::Uintptr => constant(GoLiteral::Int(0), ConstantKind::Int),
            SimpleKind::Float32 | SimpleKind::Float64 => {
                constant(GoLiteral::Token("0.0".to_string()), ConstantKind::Float)
            }
            SimpleKind::Bool => constant(GoLiteral::Bool(false), ConstantKind::Bool),
            SimpleKind::String => {
                constant(GoLiteral::Token("\"\"".to_string()), ConstantKind::String)
            }
            SimpleKind::Unit => self.unit_value(None, None),
            SimpleKind::Complex64 | SimpleKind::Complex128 => GoExpression::new_zero(go_ty),
        }
    }

    pub(in crate::lowering) fn go_zero_of_layout(&self, layout: &ValueLayout) -> GoExpression {
        if self.facts.is_interface(layout.logical_type()) {
            return GoExpression::nil();
        }

        let go_ty = layout.go_type(&self.queries());

        match layout {
            ValueLayout::Plain(plain) if let TypeKind::Simple(kind) = plain.kind() => {
                self.go_simple_zero(*kind, go_ty)
            }
            ValueLayout::Named {
                underlying,
                go_alias: true,
                ..
            } if let ValueLayout::Plain(plain) = underlying.as_ref()
                && let TypeKind::Simple(kind) = plain.kind()
                && *kind != SimpleKind::Unit =>
            {
                self.go_simple_zero(*kind, go_ty)
            }
            ValueLayout::Array { .. }
            | ValueLayout::Tuple { .. }
            | ValueLayout::Option {
                representation: GoOptionRepresentation::Tagged,
                ..
            }
            | ValueLayout::Fallible { .. } => GoExpression::empty_composite(go_ty),
            ValueLayout::Slice { .. }
            | ValueLayout::Map { .. }
            | ValueLayout::Function { .. }
            | ValueLayout::Reference { .. }
            | ValueLayout::Option { .. } => GoExpression::nil(),
            ValueLayout::Plain(plain)
                if matches!(
                    plain.kind(),
                    TypeKind::Compound {
                        kind: CompoundKind::Ref
                            | CompoundKind::Channel
                            | CompoundKind::Sender
                            | CompoundKind::Receiver,
                        ..
                    }
                ) =>
            {
                GoExpression::nil()
            }
            ValueLayout::Plain(plain)
                if let TypeKind::Nominal { id, .. } = plain.kind()
                    && matches!(self.facts.definition(id).body, DefinitionBody::Enum { .. }) =>
            {
                self.enum_zero(id, go_ty)
            }
            ValueLayout::Plain(plain)
                if let TypeKind::Nominal { id, .. } = plain.kind()
                    && matches!(
                        self.facts.definition(id).body,
                        DefinitionBody::Struct { .. }
                    ) =>
            {
                GoExpression::empty_composite(go_ty)
            }
            ValueLayout::Plain(_) | ValueLayout::Named { .. } => GoExpression::new_zero(go_ty),
        }
    }
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn go_field_map_zero(
        &self,
        owner: &Type,
        selection: &FieldSelection,
        field: &str,
        field_ty: &Type,
    ) -> Option<GoExpression> {
        let layout = self.facts.field_slot_layout(
            owner,
            Some(selection),
            MemberSlot::Named(field),
            field_ty,
        )?;
        if !matches!(layout.underlying(), ValueLayout::Map { .. }) {
            return None;
        }
        Some(GoExpression::empty_composite(layout.go_type(self)))
    }

    fn go_imported_zero(&self, ty: &Type, id: &Symbol) -> GoExpression {
        let go_ty = self.go_type(ty);
        let is_struct = matches!(
            self.facts.definition(id).body,
            DefinitionBody::Struct { .. }
        );
        let is_opaque = matches!(
            self.facts.definition(id).body,
            DefinitionBody::TypeAlias {
                alias: AliasKind::Opaque(_),
                ..
            }
        );

        if !is_struct && !is_opaque {
            return GoExpression::new_zero(go_ty);
        }
        if is_struct && let Some(fields) = self.facts.struct_fields(ty) {
            let mut pairs: Vec<(String, GoExpression)> = Vec::new();
            for (name, selection) in fields {
                let field_ty = selection.field_ty();
                let Some(zero) = self.go_field_map_zero(ty, &selection, &name, &field_ty) else {
                    continue;
                };
                pairs.push((
                    self.facts
                        .struct_field_go_name(ty, &name, GoExport::Unexported),
                    zero,
                ));
            }
            return GoExpression::struct_literal(go_ty, pairs, CompositeLayout::ByWidth);
        }
        GoExpression::empty_composite(go_ty)
    }
}

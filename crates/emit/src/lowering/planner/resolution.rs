use crate::Planner;
use crate::lookup::facts::callables::CallableDeclaration;
use crate::lookup::state::imports::rendered_qualifier;
use crate::lowering::planner::queries::PlannerQueries;
use crate::target::ir::go_expression::{CompositeLayout, GoExpressionNode};
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::values::GoExpression;
use crate::target::names::go_name::{self, GoExport};
use crate::target::names::packages::{PackageOrigin, PackageUse};
use crate::target::types::enum_layout::VariantLayout;
use syntax::ast::Expression;
use syntax::imports;
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import, is_prelude_symbol};
use syntax::program::{CallOperation, DefinitionBody};
use syntax::resolution::{CalleeName, MethodName};
use syntax::types::{Symbol, Type, TypeKind, unqualified_name};

impl Planner<'_> {
    pub(in crate::lowering) fn canonical_package(&self, package: &str) -> String {
        self.namespace
            .package_for_alias(package)
            .unwrap_or(package)
            .to_string()
    }
}

impl<'a> PlannerQueries<'_, 'a> {
    pub(in crate::lowering) fn definition_reference(&self, symbol: &Symbol) -> GoExpression {
        let package = self
            .facts
            .package_for_qualified_name(symbol)
            .expect("definition symbols are package-qualified");
        let name = &symbol[package.len() + 1..];
        if let Some((owner, method)) = name.rsplit_once('.') {
            let owner_id = format!("{package}.{owner}");
            let export = GoExport::from_visibility(self.facts.definition(symbol).visibility);
            return self.associated_reference(&owner_id, method, export);
        }
        if package == PRELUDE_PACKAGE_ID {
            return GoExpression::external_name(name.to_string());
        }
        let definition = self.facts.definition(symbol);
        let is_const = definition.is_const();
        if self.facts.is_current_package(package) {
            let go_name = if !matches!(definition.body, DefinitionBody::Value { .. }) {
                self.facts.type_go_name(symbol)
            } else if is_const {
                go_name::screaming_snake_to_camel(name)
            } else {
                let export = if definition.ty.body.as_function_type().is_some() {
                    GoExport::from_visibility(definition.visibility)
                } else {
                    GoExport::Unexported
                };

                self.names.free_function_go_name(name, export)
            };

            return self.package_member_reference(package, go_name);
        }
        self.package_member_reference(package, self.facts.package_member_go_name(package, name))
    }

    pub(in crate::lowering) fn package_use_for_package(&self, package: &str) -> PackageUse {
        if package == go_name::TEST_PRELUDE_PACKAGE {
            return PackageUse::generated(go_name::GeneratedPackage::TestKit);
        }
        let path = self.facts.go_import_path(package);
        let qualifier = match self.namespace.import_qualifier(package) {
            Some(qualifier) => qualifier.to_string(),
            None => {
                let name = imports::unaliased_binding_name(package, self.facts.go_package_names());
                rendered_qualifier(&path, name.to_string())
            }
        };

        let qualifier = if self.scope.has_binding_for_go_name(&qualifier)
            || self.scope.is_go_name_declared(&qualifier)
            || self.names.declares_name(&qualifier)
            || self.namespace.is_claimed_by_other_path(&qualifier, &path)
        {
            self.names
                .fresh_package_name(&format!("{qualifier}_pkg"), |candidate| {
                    self.scope.has_binding_for_go_name(candidate)
                        || self.scope.is_go_name_declared(candidate)
                        || self.namespace.is_claimed_by_other_path(candidate, &path)
                })
        } else {
            qualifier
        };
        self.namespace.claim_qualifier(&qualifier, &path);

        let origin = if is_go_import(package) {
            PackageOrigin::GoImport
        } else {
            PackageOrigin::Lisette
        };
        PackageUse::new(path, qualifier, origin)
    }

    pub(in crate::lowering) fn package_member_reference(
        &self,
        package: &str,
        go_name: String,
    ) -> GoExpression {
        if package == PRELUDE_PACKAGE_ID {
            return GoExpression::qualified(
                PackageUse::generated(go_name::GeneratedPackage::Prelude),
                go_name,
            );
        }
        if self.facts.is_current_package(package) {
            return GoExpression::external_name(go_name);
        }
        GoExpression::qualified(self.package_use_for_package(package), go_name)
    }

    pub(in crate::lowering) fn method_reference(&self, method: &MethodName) -> GoExpression {
        let export = GoExport::from_visibility(
            self.facts
                .known_method(&method.owner, &method.name)
                .visibility,
        );
        self.associated_reference(&method.owner, &method.name, export)
    }

    fn associated_reference(&self, owner_id: &str, method: &str, export: GoExport) -> GoExpression {
        let mut expression = self.qualify_method_call(owner_id, method, export);
        if let GoExpressionNode::Identifier(identifier) = expression.node_mut() {
            *identifier = GoIdentifier::external(identifier.spelling().to_string());
        }
        expression
    }

    pub(in crate::lowering) fn variant_make_reference(&self, symbol: &str) -> Option<GoExpression> {
        let (enum_id, make_function) = self.facts.variant_make_function(symbol)?;
        let package = self.facts.package_for_qualified_name(enum_id)?;
        Some(self.package_member_reference(package, make_function))
    }

    pub(in crate::lowering) fn check_make_function_emitted(&self, symbol: &str) {
        debug_assert!(
            self.facts.variant_enum_id(symbol).is_none_or(|enum_id| self
                .names
                .emits_make_function(enum_id, unqualified_name(symbol))),
            "internal error: the `Make` function of `{symbol}` is used but not emitted"
        );
    }

    pub(in crate::lowering) fn names_definition(&self, expression: &Expression) -> bool {
        self.resolve_callee_definition(expression.unwrap_parens())
            .0
            .is_some()
    }

    pub(in crate::lowering) fn resolve_callee_definition(
        &self,
        function: &Expression,
    ) -> (Option<CalleeName>, Option<CallableDeclaration<'a>>) {
        let id = matches!(
            function,
            Expression::Identifier { .. } | Expression::DotAccess { .. }
        )
        .then(|| self.facts.checked(function).callee().name.clone())
        .flatten();

        let declaration = id.as_ref().map(|id| self.facts.callable(id));
        (id, declaration)
    }

    pub(in crate::lowering) fn variant_literal(
        &self,
        symbol: &str,
        enum_ty: &Type,
        arguments: Vec<GoExpression>,
    ) -> Result<GoExpression, Vec<GoExpression>> {
        let Some((enum_id, variant)) = self.literal_variant(symbol, enum_ty, arguments.len())
        else {
            return Err(arguments);
        };
        let payload = variant
            .fields
            .iter()
            .map(|field| field.go_name.clone())
            .zip(arguments)
            .collect();
        Ok(GoExpression::enum_variant(
            self.go_type(enum_ty),
            self.facts.enum_form(enum_id),
            self.resolve_variant(unqualified_name(symbol), enum_id),
            payload,
            CompositeLayout::ByWidth,
        ))
    }

    pub(in crate::lowering) fn builds_value_inline(&self, call: &Expression) -> bool {
        if let Some(CallOperation::TupleStructConstructor { .. }) = self.facts.call_operation(call)
        {
            return true;
        }
        let Expression::Call {
            expression: callee,
            args,
            ..
        } = call
        else {
            return false;
        };
        self.variant_callee(callee)
            .is_some_and(|(symbol, enum_ty)| {
                self.literal_variant(&symbol, &enum_ty, args.len())
                    .is_some()
            })
    }

    pub(in crate::lowering) fn variant_callee(
        &self,
        callee: &Expression,
    ) -> Option<(Symbol, Type)> {
        let Some(CalleeName::Definition(symbol)) = self.resolve_callee_definition(callee).0 else {
            return None;
        };
        let callee_ty = callee.get_type();
        let enum_ty = callee_ty.as_function_type()?.return_type.as_ref().clone();
        Some((symbol, enum_ty))
    }

    fn literal_variant<'t>(
        &self,
        symbol: &str,
        enum_ty: &'t Type,
        arity: usize,
    ) -> Option<(&'t Symbol, &'a VariantLayout)> {
        let TypeKind::Nominal { id: enum_id, .. } = enum_ty.kind() else {
            return None;
        };
        if is_prelude_symbol(symbol) || self.facts.variant_enum_id(symbol) != Some(enum_id.as_str())
        {
            return None;
        }
        let layout = self.facts.enum_layout(enum_id);
        let variant = layout.variant(unqualified_name(symbol));
        (variant.fields.len() == arity && layout.builds_inline(variant))
            .then_some((enum_id, variant))
    }

    pub(in crate::lowering) fn qualify_method_call(
        &self,
        type_id: &str,
        method: &str,
        export: GoExport,
    ) -> GoExpression {
        match self.facts.package_for_qualified_name(type_id) {
            Some(PRELUDE_PACKAGE_ID) => self.package_member_reference(
                PRELUDE_PACKAGE_ID,
                format!(
                    "{}{}",
                    unqualified_name(type_id),
                    go_name::snake_to_camel(method)
                ),
            ),
            Some(package) if self.facts.is_foreign_package(package) => self
                .package_member_reference(
                    package,
                    go_name::associated_function_go_name(type_id, method, GoExport::Exported),
                ),
            _ => GoExpression::external_name(go_name::associated_function_go_name(
                type_id, method, export,
            )),
        }
    }

    pub(in crate::lowering) fn resolve_variant(
        &self,
        variant_name: &str,
        enum_id: &str,
    ) -> GoExpression {
        let tag_constant = self.facts.enum_tag_constant(enum_id, variant_name);
        let enum_package = if is_prelude_symbol(enum_id) {
            PRELUDE_PACKAGE_ID
        } else {
            self.facts
                .package_for_qualified_name(enum_id)
                .expect("an enum symbol is package-qualified")
        };

        self.package_member_reference(enum_package, tag_constant)
    }
}

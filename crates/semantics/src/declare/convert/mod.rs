use crate::declare::Declarer;
use crate::task::{EnvResolve, TaskState};
use crate::types::comparability::BuiltinBound;
use diagnostics::infer;
use diagnostics::resolve;
use std::iter;
use syntax::EcoString;
use syntax::ast::{Annotation, Span, VariantFields};
use syntax::program::{AliasKind, DefinitionBody};
use syntax::stringify::annotation_to_string;
use syntax::types::{
    CompoundKind, ErrorReported, FunctionParameter, SELF_TYPE_NAME, Type, TypeKind, TypeScheme,
    build_named_substitution_map, substitute,
};

use crate::model::store::Store;

mod arrays;
mod bound_checks;
mod name_errors;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TypePosition {
    Value,
    Bound,
    AliasTarget,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TypeArgumentChecks {
    All,
    NestedOnly,
    None,
}

impl TypeArgumentChecks {
    fn checks_this_level(self) -> bool {
        self == Self::All
    }

    fn nested(self) -> Self {
        match self {
            Self::NestedOnly => Self::All,
            other => other,
        }
    }
}

#[derive(Clone, Copy)]
struct WriteQualifierSite<'a> {
    reported_annotation: Option<&'a Annotation>,
    contents_span: Span,
    read_only_wrapper: Option<ReadOnlyWrapper>,
}

fn written_without_mut(annotation: &Annotation) -> String {
    let written = annotation_to_string(annotation);
    written
        .strip_prefix("mut ")
        .map_or(written.clone(), str::to_owned)
}

#[derive(Clone, Copy)]
struct ReadOnlyWrapper {
    name: &'static str,
    name_span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum VarArgsPosition {
    FinalParameter,
    OtherParameter,
    Elsewhere,
}

impl VarArgsPosition {
    pub(crate) fn of_parameter(index: usize, count: usize) -> Self {
        if index + 1 == count {
            Self::FinalParameter
        } else {
            Self::OtherParameter
        }
    }
}

#[derive(Clone, Copy)]
struct ConvertMode {
    var_args: VarArgsPosition,
    type_argument_checks: TypeArgumentChecks,
    position: TypePosition,
    read_only_wrapper: Option<ReadOnlyWrapper>,
    is_impl_target: bool,
}

impl ConvertMode {
    fn nested(self) -> Self {
        ConvertMode {
            var_args: VarArgsPosition::Elsewhere,
            type_argument_checks: self.type_argument_checks.nested(),
            position: TypePosition::Value,
            read_only_wrapper: self.read_only_wrapper,
            is_impl_target: false,
        }
    }
}

fn read_only_wrapper_name(qualified_name: &str) -> Option<&'static str> {
    match qualified_name {
        "prelude.Ref" => Some("Ref"),
        "prelude.Slice" => Some("Slice"),
        "prelude.Map" => Some("Map"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct ConstructorConversion<'a> {
    annotation: &'a Annotation,
    type_name: &'a EcoString,
    params: &'a [Annotation],
    writable: bool,
    annotation_span: Span,
    contents_span: Span,
    span: &'a Span,
    mode: ConvertMode,
}

fn value_position_bound_name<'a>(
    store: &Store,
    qualified_name: &str,
    ty: &Type,
    type_name: &'a str,
) -> Option<&'a str> {
    let target = store.nominal_definition(ty);
    let builtin = BuiltinBound::from_qualified_id(qualified_name).or_else(|| {
        target
            .and_then(|definition| definition.ty.body.get_qualified_id())
            .and_then(BuiltinBound::from_qualified_id)
    });
    match builtin {
        Some(builtin) => Some(builtin.label()),
        None => target
            .is_some_and(|definition| definition.is_constraint())
            .then_some(type_name),
    }
}

impl Declarer<'_> {
    pub(super) fn convert_bound_to_type(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
    ) -> Type {
        self.convert_with_mode(
            store,
            annotation,
            span,
            ConvertMode {
                var_args: VarArgsPosition::Elsewhere,
                type_argument_checks: TypeArgumentChecks::None,
                position: TypePosition::Bound,
                read_only_wrapper: None,
                is_impl_target: false,
            },
        )
    }

    pub(crate) fn convert_to_type(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
    ) -> Type {
        let ty = self.convert_with_mode(
            store,
            annotation,
            span,
            ConvertMode {
                var_args: VarArgsPosition::Elsewhere,
                type_argument_checks: TypeArgumentChecks::All,
                position: TypePosition::Value,
                read_only_wrapper: None,
                is_impl_target: false,
            },
        );

        store.normalized_annotation_type(&ty)
    }

    pub(super) fn convert_alias_target_to_type(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
    ) -> Type {
        let ty = self.convert_with_mode(
            store,
            annotation,
            span,
            ConvertMode {
                var_args: VarArgsPosition::Elsewhere,
                type_argument_checks: TypeArgumentChecks::All,
                position: TypePosition::AliasTarget,
                read_only_wrapper: None,
                is_impl_target: false,
            },
        );

        store.normalized_annotation_type(&ty)
    }

    pub(crate) fn convert_parameter_to_type(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
        var_args: VarArgsPosition,
    ) -> Type {
        let ty = self.convert_with_mode(
            store,
            annotation,
            span,
            ConvertMode {
                var_args,
                type_argument_checks: TypeArgumentChecks::All,
                position: TypePosition::Value,
                read_only_wrapper: None,
                is_impl_target: false,
            },
        );

        store.normalized_annotation_type(&ty)
    }

    pub(crate) fn convert_receiver_to_type(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
    ) -> Type {
        let ty = self.convert_with_mode(
            store,
            annotation,
            span,
            ConvertMode {
                var_args: VarArgsPosition::Elsewhere,
                type_argument_checks: TypeArgumentChecks::NestedOnly,
                position: TypePosition::Value,
                read_only_wrapper: None,
                is_impl_target: true,
            },
        );

        store.normalized_annotation_type(&ty)
    }

    fn convert_with_mode(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
        mode: ConvertMode,
    ) -> Type {
        match annotation {
            Annotation::Unknown => self.new_type_var(),

            Annotation::Function {
                params,
                return_type,
                ..
            } => {
                let new_params: Vec<Type> = params
                    .iter()
                    .enumerate()
                    .map(|(index, param)| {
                        self.convert_with_mode(
                            store,
                            param,
                            span,
                            ConvertMode {
                                var_args: VarArgsPosition::of_parameter(index, params.len()),
                                read_only_wrapper: None,
                                ..mode.nested()
                            },
                        )
                    })
                    .collect();
                let new_return_type = if matches!(return_type.as_ref(), Annotation::Unknown) {
                    Type::unit()
                } else {
                    self.convert_with_mode(store, return_type, span, mode.nested())
                };

                Type::function(
                    new_params.into_iter().map(FunctionParameter::new).collect(),
                    Default::default(),
                    new_return_type.into(),
                )
            }

            Annotation::Constructor { .. } => {
                self.convert_constructor_annotation(store, annotation, span, mode)
            }

            Annotation::Tuple { elements, .. } => {
                let element_types = elements
                    .iter()
                    .map(|element| self.convert_with_mode(store, element, span, mode.nested()))
                    .collect();
                Type::tuple(element_types)
            }

            Annotation::Constant {
                span: const_span, ..
            } => Type::error(
                self.sink
                    .report(infer::integer_in_type_position(*const_span)),
            ),

            Annotation::Opaque { .. } => {
                unreachable!("Annotation::Opaque should not be converted to a type")
            }
        }
    }

    fn convert_constructor_annotation(
        &mut self,
        store: &Store,
        annotation: &Annotation,
        span: &Span,
        mode: ConvertMode,
    ) -> Type {
        let Annotation::Constructor {
            name: type_name,
            params,
            writable,
            mut_span,
            span: annotation_span,
        } = annotation
        else {
            unreachable!("convert_constructor_annotation called with non-Constructor annotation");
        };
        let writable = *writable;
        let annotation_span = *annotation_span;
        let contents_span =
            mut_span.map_or(annotation_span, |mut_span| mut_span.merge(annotation_span));
        let conversion = ConstructorConversion {
            annotation,
            type_name,
            params,
            writable,
            annotation_span,
            contents_span,
            span,
            mode,
        };

        if type_name == "VarArgs"
            && let Some(error) = self.reject_misplaced_var_args(mode.var_args, annotation_span)
        {
            return error;
        }

        if type_name == "Unit"
            && params.is_empty()
            && self.resolve_type_name(store, "Unit").is_none()
        {
            return Type::unit();
        }

        if let Some(parameter_span) = self.scopes.type_param_span(type_name) {
            let parameter_name_span = Span::new(
                parameter_span.file_id,
                parameter_span.byte_offset,
                type_name.len() as u32,
            );
            self.facts.add_usage(annotation_span, parameter_name_span);
            return self.convert_type_param_annotation(conversion);
        }

        if type_name == SELF_TYPE_NAME {
            return self.convert_self_annotation(store, conversion);
        }

        if type_name == "Array" {
            return self.convert_array_constructor(store, conversion);
        }

        let Some((qualified_name, ty)) =
            self.resolve_type_with_arity(store, type_name, params.len())
        else {
            return Type::error(self.report_unresolved_type_name(
                store,
                type_name,
                annotation_span,
            ));
        };

        if let Some((kind, help)) = Self::classify_non_type_name(store, &qualified_name, type_name)
        {
            return Type::error(self.sink.report(resolve::value_in_type_position(
                type_name,
                kind,
                annotation_span,
                help,
            )));
        }

        self.track_name_usage(store, &qualified_name, type_name, annotation_span);

        if mode.position == TypePosition::Value
            && let Some(bound_name) =
                value_position_bound_name(store, &qualified_name, &ty.body, type_name)
        {
            return Type::error(self.sink.report(infer::bound_only_in_value_position(
                bound_name,
                annotation_span,
            )));
        }

        let resolved_ty = self.instantiate_constructor_type(store, conversion, &qualified_name, ty);
        self.check_constructor_type(store, conversion, &qualified_name, &resolved_ty);

        if !writable {
            return resolved_ty;
        }
        self.apply_write_qualifier(
            store,
            &qualified_name,
            resolved_ty,
            WriteQualifierSite {
                reported_annotation: (!mode.is_impl_target).then_some(annotation),
                contents_span,
                read_only_wrapper: mode.read_only_wrapper,
            },
        )
    }

    fn reject_misplaced_var_args(
        &self,
        var_args: VarArgsPosition,
        annotation_span: Span,
    ) -> Option<Type> {
        match var_args {
            VarArgsPosition::FinalParameter => None,
            VarArgsPosition::OtherParameter => Some(Type::error(
                self.sink
                    .report(infer::variadic_param_not_last(annotation_span)),
            )),
            VarArgsPosition::Elsewhere => Some(Type::error(
                self.sink
                    .report(infer::variadic_type_not_allowed(annotation_span)),
            )),
        }
    }

    fn convert_array_constructor(
        &mut self,
        store: &Store,
        conversion: ConstructorConversion<'_>,
    ) -> Type {
        let ConstructorConversion {
            annotation,
            type_name,
            params,
            writable,
            annotation_span,
            contents_span,
            span,
            mode,
        } = conversion;
        if let Some((qualified_name, _)) = TaskState::resolve_type_from_prelude(store, type_name) {
            self.track_name_usage(store, &qualified_name, type_name, annotation_span);
        }
        if writable {
            self.sink.push(infer::mut_without_effect(
                &written_without_mut(annotation),
                contents_span,
            ));
        }
        self.convert_array_annotation(store, params, annotation_span, span, mode)
    }

    fn convert_self_annotation(
        &self,
        store: &Store,
        conversion: ConstructorConversion<'_>,
    ) -> Type {
        let ConstructorConversion {
            annotation,
            params,
            writable,
            annotation_span,
            contents_span,
            mode,
            ..
        } = conversion;

        if mode.is_impl_target {
            return Type::error(
                self.sink
                    .report(resolve::self_type_as_impl_target(annotation_span)),
            );
        }
        let Some(target) = self.scopes.impl_receiver_type().cloned() else {
            return Type::error(
                self.sink
                    .report(resolve::self_type_not_supported(annotation_span)),
            );
        };

        if !params.is_empty() {
            return Type::error(self.sink.report(resolve::self_type_with_arguments(
                &target.stringify(),
                annotation_span,
            )));
        }
        if !writable {
            return target;
        }
        let qualified_name = target.get_qualified_id().unwrap_or_default().to_string();
        self.apply_write_qualifier(
            store,
            &qualified_name,
            target.make_writable(),
            WriteQualifierSite {
                reported_annotation: Some(annotation),
                contents_span,
                read_only_wrapper: mode.read_only_wrapper,
            },
        )
    }

    fn convert_type_param_annotation(&self, conversion: ConstructorConversion<'_>) -> Type {
        let ConstructorConversion {
            annotation,
            type_name,
            params,
            writable,
            annotation_span,
            contents_span,
            ..
        } = conversion;

        if !params.is_empty() {
            self.sink
                .push(infer::type_param_with_args(params.len(), annotation_span));
        }
        if writable {
            self.sink.push(infer::mut_without_effect(
                &written_without_mut(annotation),
                contents_span,
            ));
        }
        Type::parameter(type_name.into())
    }

    fn report_unresolved_type_name(
        &self,
        store: &Store,
        type_name: &str,
        annotation_span: Span,
    ) -> ErrorReported {
        if let Some((kind, help)) = self.classify_undeclared_variant(store, type_name) {
            return self.sink.report(resolve::value_in_type_position(
                type_name,
                kind,
                annotation_span,
                help,
            ));
        }
        if let Some(error) = self.unsupported_go_name_error(store, type_name, annotation_span) {
            return self.sink.report(error);
        }
        if self.may_name_uninferred_export(store, type_name) {
            return self
                .sink
                .delay_error("a type from a package that was not inferred has no diagnostic");
        }
        let prefix = type_name.split_once('.').map(|(prefix, _)| prefix);
        if prefix.is_some_and(|prefix| self.imports.may_name_failed_import(prefix)) {
            return self
                .sink
                .delay_error("a type from a failed import has no diagnostic");
        }
        let prefix_is_package =
            prefix.is_some_and(|prefix| self.imports.package_id(prefix).is_some());
        self.sink.report(resolve::type_not_found(
            type_name,
            annotation_span,
            prefix_is_package,
        ))
    }

    fn instantiate_constructor_type(
        &mut self,
        store: &Store,
        conversion: ConstructorConversion<'_>,
        qualified_name: &str,
        ty: TypeScheme,
    ) -> Type {
        let ConstructorConversion {
            type_name,
            params,
            writable,
            annotation_span,
            span,
            mode,
            ..
        } = conversion;

        let TypeScheme {
            vars: generics,
            body,
        } = ty;
        let body = if writable { body.make_writable() } else { body };

        let argument_mode = ConvertMode {
            read_only_wrapper: mode.read_only_wrapper.or_else(|| {
                read_only_wrapper_name(qualified_name)
                    .filter(|_| !writable)
                    .map(|name| ReadOnlyWrapper {
                        name,
                        name_span: Span::new(
                            annotation_span.file_id,
                            annotation_span.byte_offset,
                            type_name.len() as u32,
                        ),
                    })
            }),
            ..mode.nested()
        };

        let argument_types: Vec<Type> = params
            .iter()
            .map(|arg| self.convert_with_mode(store, arg, span, argument_mode))
            .collect();

        let arity_error = (generics.len() != params.len()).then(|| {
            let generics_as_str: Vec<String> = generics.iter().map(|s| s.to_string()).collect();
            self.sink.report(infer::type_arg_count_mismatch(
                &generics_as_str,
                params,
                &argument_types,
                *span,
            ))
        });

        if mode.type_argument_checks.checks_this_level() && qualified_name != "prelude.Map" {
            self.record_written_type_arguments(qualified_name, &argument_types, annotation_span);
        }
        if generics.is_empty() && argument_types.is_empty() {
            return body;
        }
        let filled: Vec<Type> = argument_types
            .iter()
            .cloned()
            .chain(
                arity_error
                    .into_iter()
                    .flat_map(|reported| iter::repeat(Type::error(reported))),
            )
            .take(generics.len())
            .collect();
        let map = build_named_substitution_map(&generics, &filled);
        substitute(&body, &map)
    }

    fn check_constructor_type(
        &self,
        store: &Store,
        conversion: ConstructorConversion<'_>,
        qualified_name: &str,
        resolved_ty: &Type,
    ) {
        let annotation_span = conversion.annotation_span;
        if !self.in_typedef_file(store)
            && qualified_name == "prelude.Ref"
            && conversion.params.len() == 1
            && let Some(inner) = resolved_ty.inner()
        {
            let peeled_inner = inner.resolve_in(&self.env);
            if let Some(inner_id) = peeled_inner.get_qualified_id()
                && store.get_interface(inner_id).is_some()
            {
                self.sink
                    .push(infer::ref_of_interface_type(&inner, annotation_span));
            }
        }

        if conversion.mode.type_argument_checks.checks_this_level()
            && qualified_name == "prelude.Map"
            && let Some(key_ty) = resolved_ty
                .get_type_params()
                .and_then(|parameters| parameters.first())
        {
            let in_typedef_file = self.in_typedef_file(store);
            self.check_map_key_comparable(store, key_ty, annotation_span, in_typedef_file);
        }
    }

    fn apply_write_qualifier(
        &self,
        store: &Store,
        qualified_name: &str,
        writable_ty: Type,
        site: WriteQualifierSite<'_>,
    ) -> Type {
        if !writable_qualifier_has_effect(store, qualified_name, &writable_ty) {
            if let Some(annotation) = site.reported_annotation {
                self.sink.push(infer::mut_without_effect(
                    &written_without_mut(annotation),
                    site.contents_span,
                ));
            }
            return writable_ty.shallow_demoted();
        }
        if let Some(wrapper) = site.read_only_wrapper {
            self.sink.push(infer::mut_under_read_only_wrapper(
                wrapper.name,
                wrapper.name_span,
                site.contents_span,
            ));
        }
        writable_ty
    }

    fn resolve_type_with_arity(
        &self,
        store: &Store,
        type_name: &str,
        expected_arity: usize,
    ) -> Option<(String, TypeScheme)> {
        let arity_of = |ty: &TypeScheme| ty.vars.len();

        if !type_name.contains('.')
            && is_reserved_prelude_generic(type_name)
            && let Some((pname, pty)) = TaskState::resolve_type_from_prelude(store, type_name)
            && arity_of(&pty) == expected_arity
        {
            return Some((pname, pty));
        }

        if let Some((qname, ty)) = self.resolve_type_name(store, type_name) {
            if arity_of(&ty) == expected_arity {
                return Some((qname, ty));
            }
            if !type_name.contains('.')
                && let Some((pname, pty)) = TaskState::resolve_type_from_prelude(store, type_name)
                && arity_of(&pty) == expected_arity
            {
                return Some((pname, pty));
            }
            return Some((qname, ty));
        }

        TaskState::resolve_type_from_prelude(store, type_name)
    }

    pub(crate) fn instantiate_from_annotations(
        &mut self,
        store: &Store,
        generics: &[EcoString],
        body: &Type,
        type_args: &[Annotation],
        span: &Span,
    ) -> (Type, Vec<(Annotation, Type)>) {
        let args: Vec<(Annotation, Type)> = type_args
            .iter()
            .map(|annotation| {
                (
                    annotation.clone(),
                    self.convert_to_type(store, annotation, span),
                )
            })
            .collect();

        let missing = (args.len() < generics.len()).then(|| {
            self.sink
                .delay_error("a missing type argument was rejected without a diagnostic")
        });
        let filled: Vec<Type> = args
            .iter()
            .map(|(_, ty)| ty.clone())
            .chain(
                missing
                    .into_iter()
                    .flat_map(|reported| iter::repeat(Type::error(reported))),
            )
            .take(generics.len())
            .collect();
        let map = build_named_substitution_map(generics, &filled);

        (substitute(body, &map), args)
    }
}

fn is_reserved_prelude_generic(name: &str) -> bool {
    matches!(name, "Option" | "Result" | "Partial") || CompoundKind::from_name(name).is_some()
}

fn writable_qualifier_has_effect(store: &Store, qualified_name: &str, resolved_ty: &Type) -> bool {
    if !resolved_ty.is_writable() {
        return false;
    }
    let TypeKind::Nominal { .. } = resolved_ty.kind() else {
        return true;
    };
    if resolved_ty.is_unknown() {
        return true;
    }
    let package = qualified_name
        .rsplit_once('.')
        .map_or("", |(package, _)| package);
    if store.go_package_names.contains_key(package) {
        return true;
    }
    let Some(definition) = store.get_definition(qualified_name) else {
        return true;
    };
    match &definition.body {
        DefinitionBody::TypeAlias {
            alias: AliasKind::Opaque(_),
            ..
        } => true,
        DefinitionBody::TypeAlias { .. } => match resolved_ty.get_qualified_id() {
            Some(underlying_name) if underlying_name != qualified_name => {
                writable_qualifier_has_effect(store, underlying_name, resolved_ty)
            }
            _ => resolved_ty.is_writable(),
        },
        DefinitionBody::Struct { fields, .. } => fields
            .as_slice()
            .iter()
            .any(|field| field.ty.demotion_changes()),
        DefinitionBody::Enum { variants, .. } => variants
            .iter()
            .flat_map(|variant| match &variant.fields {
                VariantFields::Unit => [].as_slice(),
                VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
            })
            .any(|field| field.ty.demotion_changes()),
        _ => true,
    }
}

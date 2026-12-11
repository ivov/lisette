use diagnostics::infer;
use std::ptr;

use crate::model::store::Store;
use diagnostics::LocalSink;
use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{Binding, EnumVariant, Expression, Generic, Pattern, Span};
use syntax::package_id::is_go_import;
use syntax::program::{AliasKind, Definition, DefinitionBody};
use syntax::resolution::{CalleeName, resolved_callee, resolved_instantiation};
use syntax::types::{Symbol, Type, TypeKind, unqualified_name};

pub(crate) fn run(store: &Store, sink: &LocalSink) {
    let mut graph = Graph::new(store);
    graph.insert_type_definitions();
    for (body, parameter_vertices, span) in graph.insert_functions() {
        graph.insert_body(body, &parameter_vertices, span);
    }
    graph.check_growing_cycles(sink);
}

#[derive(Clone)]
enum Site {
    Call {
        function: EcoString,
        parameter: EcoString,
    },
    Declaration {
        owner: EcoString,
        origin: TypeOrigin,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TypeOrigin {
    Written,
    Inferred,
}

struct GrowingEdge {
    source: usize,
    target: usize,
    parameter: EcoString,
    argument: Type,
    span: Span,
    site: Site,
}

struct AliasSummary {
    uses_parameter: Vec<bool>,
    identity_position: Option<usize>,
}

type ParameterVertices = FxHashMap<EcoString, usize>;

struct Graph<'a> {
    store: &'a Store,
    vertices: FxHashMap<(EcoString, usize), usize>,
    edges: Vec<Vec<usize>>,
    growing_edges: Vec<GrowingEdge>,
    function_parameter_vertices: FxHashMap<EcoString, ParameterVertices>,
    ordered_parameters: FxHashMap<EcoString, (Vec<(EcoString, usize)>, usize)>,
    aliases: FxHashMap<Symbol, Option<AliasSummary>>,
    summarizing: FxHashSet<Symbol>,
}

impl<'a> Graph<'a> {
    fn new(store: &'a Store) -> Self {
        Self {
            store,
            vertices: FxHashMap::default(),
            edges: Vec::new(),
            growing_edges: Vec::new(),
            function_parameter_vertices: FxHashMap::default(),
            ordered_parameters: FxHashMap::default(),
            aliases: FxHashMap::default(),
            summarizing: FxHashSet::default(),
        }
    }

    fn vertex_or_insert(&mut self, owner: &EcoString, position: usize) -> usize {
        let next = self.edges.len();
        let vertex = *self
            .vertices
            .entry((owner.clone(), position))
            .or_insert(next);
        if vertex == next {
            self.edges.push(Vec::new());
        }
        vertex
    }

    fn type_vertex(&mut self, id: &Symbol, position: usize) -> Option<usize> {
        let generics = self.store.get_definition(id)?.body.generics()?;
        (!is_go_import(id) && position < generics.len())
            .then(|| self.vertex_or_insert(id.as_eco(), position))
    }

    fn insert_type_definitions(&mut self) {
        let store = self.store;
        let packages = store.packages().values();
        for package in packages.filter(|package| !is_go_import(&package.id)) {
            for (id, definition) in &package.definitions {
                let generics = definition.body.generics().unwrap_or_default();
                if generics.is_empty() || embeds_itself(store, id) {
                    continue;
                }
                let parameter_vertices: ParameterVertices = (0..generics.len())
                    .filter_map(|position| {
                        let vertex = self.type_vertex(id, position)?;
                        Some((generics[position].name.clone(), vertex))
                    })
                    .collect();
                let span = definition.name_span.unwrap_or_else(Span::dummy);
                let is_interface = matches!(definition.body, DefinitionBody::Interface { .. });
                let mut types: Vec<(&Type, Span)> = generics
                    .iter()
                    .filter_map(Generic::resolved_bounds)
                    .flatten()
                    .filter(|bound| !is_interface || bound.get_qualified_id() != Some(id))
                    .map(|bound| (bound, span))
                    .collect();
                match &definition.body {
                    DefinitionBody::Struct { fields, .. } => {
                        types.extend(fields.iter().map(|field| (&field.ty, field.name_span)));
                    }
                    DefinitionBody::Enum { variants, .. } => {
                        types.extend(variants.iter().flat_map(variant_field_types));
                    }
                    DefinitionBody::Interface { definition } => {
                        types.extend(definition.parents.iter().map(|parent| (parent, span)));
                        types.extend(
                            definition
                                .methods
                                .values()
                                .map(|method| (&method.ty.body, method.name_span.unwrap_or(span))),
                        );
                    }
                    DefinitionBody::TypeAlias {
                        alias: AliasKind::Transparent { target, .. },
                        ..
                    } => types.push((target, span)),
                    _ => {}
                }
                for (ty, span) in types {
                    self.insert_type(ty, &parameter_vertices, span, TypeOrigin::Written);
                }
            }
        }
    }

    fn insert_functions(&mut self) -> Vec<(&'a Expression, ParameterVertices, Span)> {
        let store = self.store;
        let mut bodies = Vec::new();
        #[expect(clippy::iter_over_hash_type)]
        for package in store.packages().values() {
            for item in package.source_files().flat_map(|file| &file.items) {
                match item {
                    Expression::Function { name, generics, .. } => {
                        let symbol = Symbol::from_parts(&package.id, name);
                        let parameter_vertices = self.insert_function(&symbol, generics.iter(), 0);
                        bodies.extend(self.insert_signature(item, &[], parameter_vertices));
                    }
                    Expression::ImplBlock {
                        ty,
                        generics,
                        methods,
                        ..
                    } => self.insert_impl_block(ty, generics, methods, &mut bodies),
                    _ => {}
                }
            }
        }
        bodies
    }

    fn insert_impl_block(
        &mut self,
        ty: &Type,
        generics: &[Generic],
        methods: &'a [Expression],
        bodies: &mut Vec<(&'a Expression, ParameterVertices, Span)>,
    ) {
        let store = self.store;
        let is_alias = ty.spelling().is_some()
            || ty
                .get_qualified_id()
                .and_then(|id| store.get_definition(id))
                .is_some_and(Definition::is_type_alias);
        let receiver = ty.receiver_shape();
        let TypeKind::Nominal { id, params, .. } = receiver.kind() else {
            return;
        };
        if is_alias {
            return;
        }
        for method in methods {
            let Expression::Function {
                name,
                generics: method_generics,
                params: parameters,
                ..
            } = method
            else {
                continue;
            };
            let symbol = id.with_segment(name);
            let (parameter_vertices, impl_generics) = if is_go_method(store, id, name, parameters) {
                (self.insert_go_method(&symbol, id, params), &[][..])
            } else {
                let parameter_vertices = self.insert_function(
                    &symbol,
                    generics.iter().chain(method_generics),
                    generics.len(),
                );
                match receiver_generics(store, id, params, generics) {
                    Some(declared) => {
                        self.insert_receiver_bounds(
                            declared,
                            generics,
                            &parameter_vertices,
                            method,
                        );
                        (parameter_vertices, &[][..])
                    }
                    None => (parameter_vertices, generics),
                }
            };

            bodies.extend(self.insert_signature(method, impl_generics, parameter_vertices));
        }
    }

    fn insert_receiver_bounds(
        &mut self,
        declared: &[Generic],
        generics: &[Generic],
        parameter_vertices: &ParameterVertices,
        method: &Expression,
    ) {
        let Expression::Function { name_span, .. } = method else {
            return;
        };
        let renamed: ParameterVertices = declared
            .iter()
            .zip(generics)
            .filter_map(|(declared, generic)| {
                Some((
                    declared.name.clone(),
                    *parameter_vertices.get(&generic.name)?,
                ))
            })
            .collect();
        for bound in declared
            .iter()
            .filter_map(Generic::resolved_bounds)
            .flatten()
        {
            self.insert_type(bound, &renamed, *name_span, TypeOrigin::Written);
        }
    }

    fn insert_function<'g>(
        &mut self,
        symbol: &Symbol,
        generics: impl Iterator<Item = &'g Generic>,
        own_generics_start: usize,
    ) -> ParameterVertices {
        let parameters: Vec<(EcoString, usize)> = generics
            .enumerate()
            .map(|(position, generic)| {
                let vertex = self.vertex_or_insert(symbol.as_eco(), position);
                (generic.name.clone(), vertex)
            })
            .collect();
        let parameter_vertices: ParameterVertices = parameters.iter().cloned().collect();
        self.ordered_parameters
            .insert(symbol.as_eco().clone(), (parameters, own_generics_start));
        self.function_parameter_vertices
            .insert(symbol.as_eco().clone(), parameter_vertices.clone());
        parameter_vertices
    }

    fn insert_go_method(
        &mut self,
        symbol: &Symbol,
        receiver: &Symbol,
        arguments: &[Type],
    ) -> ParameterVertices {
        let mut parameter_vertices = ParameterVertices::default();
        for (position, argument) in arguments.iter().enumerate() {
            if let TypeKind::Parameter(name) = argument.kind()
                && let Some(vertex) = self.type_vertex(receiver, position)
            {
                parameter_vertices.insert(name.clone(), vertex);
            }
        }
        self.function_parameter_vertices
            .insert(symbol.as_eco().clone(), parameter_vertices.clone());
        parameter_vertices
    }

    fn insert_signature(
        &mut self,
        function: &'a Expression,
        impl_generics: &[Generic],
        parameter_vertices: ParameterVertices,
    ) -> Option<(&'a Expression, ParameterVertices, Span)> {
        let Expression::Function {
            name_span,
            generics,
            params: parameters,
            return_type,
            body,
            ..
        } = function
        else {
            return None;
        };
        if parameter_vertices.is_empty() {
            return None;
        }
        let bounds = impl_generics
            .iter()
            .chain(generics)
            .filter_map(Generic::resolved_bounds)
            .flatten();
        for ty in parameters
            .iter()
            .map(|p| &p.ty)
            .chain([return_type])
            .chain(bounds)
        {
            self.insert_type(ty, &parameter_vertices, *name_span, TypeOrigin::Written);
        }
        Some((body.definition()?, parameter_vertices, *name_span))
    }

    fn insert_body(
        &mut self,
        body: &Expression,
        parameter_vertices: &ParameterVertices,
        span: Span,
    ) {
        let mut stack = vec![(body, None)];
        while let Some((expression, call_span)) = stack.pop() {
            let reference = match expression {
                Expression::Function { .. } => continue,
                Expression::Identifier { .. } | Expression::DotAccess { .. } => {
                    resolved_instantiation(expression)
                        .filter(|instantiation| !instantiation.is_empty())
                        .and_then(|instantiation| {
                            Some((resolved_callee(expression)?.qualified_name(), instantiation))
                        })
                }
                _ => None,
            };

            if let Some((definition, instantiation)) = reference {
                let definition: &str = &definition;
                let span = call_span.unwrap_or_else(|| expression.get_span());
                for (parameter, argument) in instantiation.iter() {
                    self.insert_instantiation_edges(
                        definition,
                        parameter,
                        argument,
                        parameter_vertices,
                        span,
                    );
                }
            }
            if let Some(ty) = expression.type_ref() {
                self.insert_type(ty, parameter_vertices, span, TypeOrigin::Inferred);
            }
            if let Expression::Call {
                expression: callee,
                type_arguments,
                span,
                ..
            } = expression
                && let Some(arguments) = type_arguments.resolved_types()
            {
                self.insert_type_arguments(callee, arguments.iter(), parameter_vertices, *span);
            }
            let callee = match expression {
                Expression::Call {
                    expression: callee,
                    span,
                    ..
                } => Some((callee.as_ref(), *span)),
                _ => None,
            };

            let first_child = stack.len();
            expression.for_each_child(|child| {
                let call_span = callee.filter(|(callee, _)| ptr::eq(*callee, child));
                stack.push((child, call_span.map(|(_, span)| span)));
            });
            stack[first_child..].reverse();
        }
    }

    fn insert_type_arguments<'t>(
        &mut self,
        callee: &Expression,
        arguments: impl Iterator<Item = &'t Type>,
        parameter_vertices: &ParameterVertices,
        span: Span,
    ) {
        let callee = resolved_callee(callee);
        let arguments: Vec<&Type> = arguments.collect();
        let (all_parameters, own_generics_start) = callee
            .as_ref()
            .and_then(|callee| {
                self.ordered_parameters
                    .get(callee.qualified_name().as_str())
            })
            .cloned()
            .unwrap_or_default();
        let parameters = if arguments.len() == all_parameters.len() {
            &all_parameters[..]
        } else {
            &all_parameters[own_generics_start.min(all_parameters.len())..]
        };
        let function_name = callee.as_ref().map_or("", CalleeName::last_segment);
        for (position, argument) in arguments.into_iter().enumerate() {
            self.insert_type(argument, parameter_vertices, span, TypeOrigin::Inferred);
            if let Some((parameter, target)) = parameters.get(position) {
                let site = Site::Call {
                    function: function_name.into(),
                    parameter: parameter.clone(),
                };
                self.insert_argument_edges(*target, argument, parameter_vertices, span, &site);
            }
        }
    }

    fn insert_instantiation_edges(
        &mut self,
        definition: &str,
        parameter: &EcoString,
        argument: &Type,
        parameter_vertices: &ParameterVertices,
        span: Span,
    ) {
        let (owner, member) = definition.rsplit_once('.').unwrap_or(("", definition));
        let callee_vertices = self
            .function_parameter_vertices
            .get(definition)
            .or_else(|| {
                let owner = self.store.nominal_name(owner)?;
                self.function_parameter_vertices
                    .get(owner.with_segment(member).as_eco())
            });
        let Some(&target) = callee_vertices.and_then(|vertices| vertices.get(parameter)) else {
            return;
        };
        let site = Site::Call {
            function: member.into(),
            parameter: parameter.clone(),
        };
        self.insert_argument_edges(target, argument, parameter_vertices, span, &site);
    }

    fn insert_type(
        &mut self,
        ty: &Type,
        parameter_vertices: &ParameterVertices,
        span: Span,
        origin: TypeOrigin,
    ) {
        let mut stack = vec![written_form(ty)];
        while let Some(ty) = stack.pop() {
            stack.extend(ty.children().rev().map(written_form));
            let TypeKind::Nominal { id, params, .. } = ty.kind() else {
                continue;
            };
            if self
                .alias_summary(id)
                .is_some_and(|alias| alias.identity_position.is_some())
            {
                continue;
            }
            let site = Site::Declaration {
                owner: unqualified_name(id).into(),
                origin,
            };
            for (position, argument) in params.iter().enumerate() {
                if let Some(target) = self.type_vertex(id, position) {
                    self.insert_argument_edges(target, argument, parameter_vertices, span, &site);
                }
            }
        }
    }

    fn insert_argument_edges(
        &mut self,
        target: usize,
        argument: &Type,
        parameter_vertices: &ParameterVertices,
        span: Span,
        site: &Site,
    ) {
        let mut parameters = Vec::new();
        self.collect_mentioned_parameters(argument, &mut parameters);
        let bare_parameter = match self.without_identity_aliases(argument).kind() {
            TypeKind::Parameter(name) => Some(name.clone()),
            _ => None,
        };
        let mut seen = FxHashSet::default();
        for parameter in parameters {
            let Some(&source) = parameter_vertices.get(&parameter) else {
                continue;
            };
            if !seen.insert(source) {
                continue;
            }
            self.edges[source].push(target);
            if bare_parameter.as_ref() != Some(&parameter) {
                self.growing_edges.push(GrowingEdge {
                    source,
                    target,
                    parameter,
                    argument: argument.clone(),
                    span,
                    site: site.clone(),
                });
            }
        }
    }

    fn collect_mentioned_parameters(&mut self, ty: &Type, parameters: &mut Vec<EcoString>) {
        let mut stack = vec![written_form(ty)];
        while let Some(ty) = stack.pop() {
            let alias = match ty.kind() {
                TypeKind::Nominal { id, .. } => self.alias_summary(id),
                _ => None,
            };
            match (ty.kind(), alias) {
                (TypeKind::Parameter(name), _) => parameters.push(name.clone()),
                (TypeKind::Nominal { params, .. }, Some(alias)) => {
                    let used = params.iter().zip(&alias.uses_parameter);
                    stack.extend(
                        used.filter(|(_, used)| **used)
                            .map(|(argument, _)| written_form(argument)),
                    );
                }
                _ => stack.extend(ty.children().map(written_form)),
            }
        }
    }

    fn without_identity_aliases(&mut self, ty: &Type) -> Type {
        let mut ty = written_form(ty);
        while let TypeKind::Nominal { id, params, .. } = ty.kind()
            && let Some(position) = self
                .alias_summary(id)
                .and_then(|alias| alias.identity_position)
        {
            ty = written_form(&params[position]);
        }
        ty
    }

    fn alias_summary(&mut self, id: &Symbol) -> Option<&AliasSummary> {
        if !self.aliases.contains_key(id) && !self.summarizing.contains(id) {
            self.summarize_aliases(id);
        }
        self.aliases.get(id)?.as_ref()
    }

    fn summarize_aliases(&mut self, id: &Symbol) {
        let store = self.store;
        let mut stack = vec![(id.clone(), false)];
        while let Some((current, targets_queued)) = stack.pop() {
            if self.aliases.contains_key(&current) {
                continue;
            }
            let Some(DefinitionBody::TypeAlias {
                generics,
                alias: AliasKind::Transparent { target, .. },
                ..
            }) = store
                .get_definition(&current)
                .map(|definition| &definition.body)
            else {
                self.aliases.insert(current, None);
                continue;
            };
            if !targets_queued {
                if self.summarizing.insert(current.clone()) {
                    stack.push((current, true));
                    self.push_unsummarized(target, &mut stack);
                }
                continue;
            }
            let mut mentioned = Vec::new();
            self.collect_mentioned_parameters(target, &mut mentioned);
            let identity_position = match self.without_identity_aliases(target).kind() {
                TypeKind::Parameter(name) => generics.iter().position(|g| &g.name == name),
                _ => None,
            };
            let uses_parameter = generics
                .iter()
                .map(|g| mentioned.contains(&g.name))
                .collect();
            self.summarizing.remove(&current);
            self.aliases.insert(
                current,
                Some(AliasSummary {
                    uses_parameter,
                    identity_position,
                }),
            );
        }
    }

    fn push_unsummarized(&self, target: &Type, stack: &mut Vec<(Symbol, bool)>) {
        let mut nested = vec![written_form(target)];
        while let Some(ty) = nested.pop() {
            if let TypeKind::Nominal { id, .. } = ty.kind()
                && !self.aliases.contains_key(id)
                && !self.summarizing.contains(id)
            {
                stack.push((id.clone(), false));
            }
            nested.extend(ty.children().map(written_form));
        }
    }

    fn check_growing_cycles(mut self, sink: &LocalSink) {
        let components = strongly_connected_components(&self.edges);
        self.growing_edges.sort_by_key(|edge| {
            let is_declaration = matches!(edge.site, Site::Declaration { .. });
            (is_declaration, edge.span.file_id, edge.span.byte_offset)
        });
        let mut reported_components = FxHashSet::default();
        let mut reported_spans = FxHashSet::default();
        for edge in &self.growing_edges {
            let component = components[edge.source];
            if component != components[edge.target]
                || reported_spans.contains(&edge.span)
                || !reported_components.insert(component)
            {
                continue;
            }
            reported_spans.insert(edge.span);
            sink.push(match &edge.site {
                Site::Call {
                    function,
                    parameter,
                } => infer::growing_call_type_argument(
                    parameter,
                    &edge.argument,
                    function,
                    edge.span,
                ),
                Site::Declaration { owner, origin } => {
                    let argument = if *origin == TypeOrigin::Inferred {
                        edge.argument.without_permissions()
                    } else {
                        edge.argument.clone()
                    };
                    infer::growing_declaration_type_argument(
                        &edge.parameter,
                        &argument,
                        owner,
                        edge.span,
                    )
                }
            });
        }
    }
}

fn written_form(ty: &Type) -> Type {
    ty.written_alias().unwrap_or_else(|| ty.clone())
}

fn receiver_generics<'s>(
    store: &'s Store,
    receiver: &Symbol,
    arguments: &[Type],
    generics: &[Generic],
) -> Option<&'s [Generic]> {
    let declared = store.get_definition(receiver)?.body.generics()?;
    let matches = declared.len() == generics.len()
        && arguments.len() == generics.len()
        && arguments
            .iter()
            .zip(generics)
            .all(|(argument, generic)| matches!(argument.kind(), TypeKind::Parameter(name) if name == &generic.name));
    matches.then_some(declared)
}

fn is_go_method(store: &Store, receiver: &Symbol, name: &str, parameters: &[Binding]) -> bool {
    let has_receiver = parameters.first().is_some_and(|first| {
        matches!(&first.pattern, Pattern::Identifier { identifier, .. } if identifier == "self")
    });
    has_receiver && !store.is_ufcs_method(receiver, name)
}

fn embeds_itself(store: &Store, name: &Symbol) -> bool {
    let parents = |name: &str| {
        let interface = store.get_interface(name);
        let parents = interface
            .into_iter()
            .flat_map(|interface| &interface.parents);
        parents
            .filter_map(Type::get_qualified_id)
            .collect::<Vec<_>>()
    };

    let mut stack = parents(name);
    let mut walked = FxHashSet::default();
    while let Some(parent) = stack.pop() {
        if parent == name.as_str() {
            return true;
        }
        if walked.insert(parent) {
            stack.extend(parents(parent));
        }
    }
    false
}

fn variant_field_types(variant: &EnumVariant) -> impl Iterator<Item = (&Type, Span)> {
    variant.fields.iter().map(|field| {
        let span = [field.name_span, field.annotation.get_span()]
            .into_iter()
            .find(|span| !span.is_dummy());
        (&field.ty, span.unwrap_or(variant.name_span))
    })
}

fn strongly_connected_components(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut walked = vec![false; edges.len()];
    let mut order = Vec::with_capacity(edges.len());
    for root in 0..edges.len() {
        let mut stack = vec![(root, false)];
        while let Some((node, finished)) = stack.pop() {
            if finished {
                order.push(node);
            } else if !walked[node] {
                walked[node] = true;
                stack.push((node, true));
                stack.extend(edges[node].iter().map(|&next| (next, false)));
            }
        }
    }
    let mut reverse = vec![Vec::new(); edges.len()];
    for (from, targets) in edges.iter().enumerate() {
        for &to in targets {
            reverse[to].push(from);
        }
    }
    let mut components = vec![usize::MAX; edges.len()];
    for root in order.into_iter().rev() {
        if components[root] != usize::MAX {
            continue;
        }
        components[root] = root;
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            for &next in &reverse[node] {
                if components[next] == usize::MAX {
                    components[next] = root;
                    stack.push(next);
                }
            }
        }
    }
    components
}

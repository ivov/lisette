use crate::input::ProjectKind;
use crate::input::ScriptUnit;
use crate::model::store;
use crate::task::resolution::ImportState;
use crate::task::*;
use syntax::EcoString;
use syntax::ast::Span;
use syntax::program::TestFunction;
use syntax::types::SimpleKind;

#[derive(Debug, Clone)]
pub struct Cursor {
    location: CursorLocation,
}

#[derive(Debug, Clone)]
enum CursorLocation {
    Package { package_id: String },
    File { package_id: String, file_id: u32 },
}

impl Cursor {
    fn package(package_id: impl Into<String>) -> Self {
        Self {
            location: CursorLocation::Package {
                package_id: package_id.into(),
            },
        }
    }

    pub fn package_id(&self) -> &str {
        match &self.location {
            CursorLocation::Package { package_id } | CursorLocation::File { package_id, .. } => {
                package_id
            }
        }
    }

    pub(crate) fn file_id(&self) -> Option<u32> {
        match &self.location {
            CursorLocation::Package { .. } => None,
            CursorLocation::File { file_id, .. } => Some(*file_id),
        }
    }

    pub(super) fn file(package_id: impl Into<String>, file_id: u32) -> Self {
        Self {
            location: CursorLocation::File {
                package_id: package_id.into(),
                file_id,
            },
        }
    }
}

#[derive(Debug)]
pub(crate) struct InferredFile {
    pub(crate) id: u32,
    pub(crate) items: Vec<Expression>,
}

/// The parts of a checker task that survive after its local inference state is
/// discarded.
pub(crate) struct TaskOutput {
    facts: Facts,
    pending: PendingWork,
    sink: LocalSink,
}

#[derive(Default)]
pub(crate) struct PendingWork {
    pub(crate) equality_attributes: Vec<EqualityAttributes>,
    pub(crate) written_type_arguments: Vec<WrittenTypeArguments>,
    pub(crate) bound_map_keys: Vec<BoundMapKey>,
    pub(crate) test_functions: Vec<TestFunction>,
    pub(crate) array_size_checks: Vec<PendingArraySizeCheck>,
    pub(crate) interface_conflict_checks: Vec<PendingInterfaceConflictCheck>,
}

#[derive(Debug, Clone)]
pub(crate) enum DerivedAttributeTarget {
    Struct {
        name: EcoString,
    },
    Enum {
        name: EcoString,
        name_span: Span,
        is_generic: bool,
        payload_variant_span: Option<Span>,
    },
    Misplaced,
}

/// One source occurrence of an attribute that synthesizes a type capability.
///
/// Placement is classified once for all three attributes. This keeps additions to
/// the AST from being accepted or rejected differently by parallel scanners.
#[derive(Debug, Clone)]
pub(crate) struct DerivedAttribute {
    pub(crate) span: Span,
    pub(crate) has_args: bool,
    pub(crate) target: DerivedAttributeTarget,
}

pub(crate) struct DerivedAttributeContext {
    pub(crate) package_id: String,
    pub(crate) is_d_lis: bool,
}

pub(crate) struct EqualityAttributes {
    pub(crate) context: DerivedAttributeContext,
    pub(crate) candidates: Vec<DerivedAttribute>,
}

pub(crate) struct WrittenTypeArguments {
    pub(crate) definition: EcoString,
    pub(crate) arguments: Vec<Type>,
    pub(crate) span: Span,
    pub(crate) available_bounds: Vec<(EcoString, Vec<Type>)>,
    pub(crate) parameter_spans: Vec<(EcoString, Span)>,
}

pub(crate) struct BoundMapKey {
    pub(crate) key: Type,
    pub(crate) span: Span,
    pub(crate) available_bounds: Vec<(EcoString, Vec<Type>)>,
    pub(crate) is_lis: bool,
}

/// An array size whose constant was typed by a name that had not resolved yet.
pub(crate) struct PendingArraySizeCheck {
    pub(crate) qualified_name: String,
    pub(crate) name: EcoString,
    pub(crate) span: Span,
}

pub(crate) struct PendingInterfaceConflictCheck {
    pub(crate) qualified_name: String,
    pub(crate) name: EcoString,
    pub(crate) span: Span,
}

impl PendingWork {
    pub(crate) fn merge(&mut self, other: Self) {
        let Self {
            equality_attributes,
            written_type_arguments,
            bound_map_keys,
            test_functions,
            array_size_checks,
            interface_conflict_checks,
        } = other;
        self.equality_attributes.extend(equality_attributes);
        self.written_type_arguments.extend(written_type_arguments);
        self.bound_map_keys.extend(bound_map_keys);
        self.test_functions.extend(test_functions);
        self.array_size_checks.extend(array_size_checks);
        self.interface_conflict_checks
            .extend(interface_conflict_checks);
    }

    fn freeze(&mut self, env: &TypeEnv) {
        let Self {
            written_type_arguments,
            bound_map_keys,
            equality_attributes: _,
            test_functions: _,
            array_size_checks: _,
            interface_conflict_checks: _,
        } = self;
        for written in written_type_arguments {
            for argument in &mut written.arguments {
                env.resolve_in_place(argument);
            }
            for (_, bounds) in &mut written.available_bounds {
                for bound in bounds {
                    env.resolve_in_place(bound);
                }
            }
        }
        for map_key in bound_map_keys {
            env.resolve_in_place(&mut map_key.key);
            for (_, bounds) in &mut map_key.available_bounds {
                for bound in bounds {
                    env.resolve_in_place(bound);
                }
            }
        }
    }
}

/// A consistent read-only snapshot from which parallel checker tasks start.
pub(crate) struct TaskSeed {
    binding_ids: Arc<BindingIdAllocator>,
    project_kind: ProjectKind,
    script: Option<ScriptUnit>,
    keeps_all_checked_bodies: bool,
}

impl TaskSeed {
    pub(crate) fn spawn(&self) -> TaskState {
        TaskState::new(
            self.binding_ids.clone(),
            LocalSink::new(),
            self.project_kind,
            store::ENTRY_PACKAGE_ID,
            self.script,
            self.keeps_all_checked_bodies,
        )
    }
}

/// Per-task mutable state. Semantic reads come directly from a shared [`Store`].
pub struct TaskState {
    pub env: TypeEnv,
    pub(crate) scopes: Scopes,
    pub cursor: Cursor,
    pub(crate) imports: ImportState,
    pub sink: LocalSink,
    pub facts: Facts,
    pub(crate) project_kind: ProjectKind,
    pub(crate) script: Option<ScriptUnit>,
    pub(crate) pending: PendingWork,
    pub(crate) keeps_all_checked_bodies: bool,
}

impl TaskState {
    fn new(
        binding_ids: Arc<BindingIdAllocator>,
        sink: LocalSink,
        project_kind: ProjectKind,
        package_id: impl Into<String>,
        script: Option<ScriptUnit>,
        keeps_all_checked_bodies: bool,
    ) -> Self {
        Self {
            env: TypeEnv::new(),
            scopes: Scopes::new(),
            cursor: Cursor::package(package_id),
            imports: ImportState::new(),
            sink,
            facts: Facts::new(binding_ids),
            project_kind,
            script,
            pending: PendingWork::default(),
            keeps_all_checked_bodies,
        }
    }

    pub fn for_package(package_id: impl Into<String>) -> Self {
        Self::new(
            Arc::new(BindingIdAllocator::new()),
            LocalSink::new(),
            ProjectKind::Binary,
            package_id,
            None,
            true,
        )
    }

    pub(crate) fn with_sink(
        sink: LocalSink,
        project_kind: ProjectKind,
        script: Option<ScriptUnit>,
        keeps_all_checked_bodies: bool,
    ) -> Self {
        Self::new(
            Arc::new(BindingIdAllocator::new()),
            sink,
            project_kind,
            store::ENTRY_PACKAGE_ID,
            script,
            keeps_all_checked_bodies,
        )
    }

    pub(crate) fn worker_seed(&self) -> TaskSeed {
        TaskSeed {
            binding_ids: self.facts.allocator(),
            project_kind: self.project_kind,
            script: self.script,
            keeps_all_checked_bodies: self.keeps_all_checked_bodies,
        }
    }

    pub(crate) fn into_output(mut self) -> TaskOutput {
        self.pending.freeze(&self.env);
        self.facts.visit_deferred_types_mut(|ty| {
            self.env.resolve_in_place(ty);
        });
        let Self {
            env: _,
            scopes: _,
            cursor: _,
            imports: _,
            sink,
            facts,
            project_kind: _,
            script: _,
            pending,
            keeps_all_checked_bodies: _,
        } = self;
        TaskOutput {
            facts,
            pending,
            sink,
        }
    }

    pub(crate) fn absorb_outputs(&mut self, outputs: Vec<TaskOutput>) {
        let mut sinks = Vec::with_capacity(outputs.len());
        for output in outputs {
            let TaskOutput {
                facts,
                pending,
                sink,
            } = output;
            self.facts.merge(facts);
            self.pending.merge(pending);
            sinks.push(sink);
        }
        self.sink.absorb(sinks);
    }

    pub fn new_type_var(&mut self) -> Type {
        let id = self.env.fresh();
        Type::Var { id, hint: None }
    }

    pub(crate) fn new_type_var_with_hint(&mut self, hint: &str) -> Type {
        let hint: EcoString = hint.into();
        let id = self.env.fresh();
        Type::Var {
            id,
            hint: Some(hint),
        }
    }

    pub(crate) fn type_from_literal_expression(&mut self, expression: &Expression) -> Option<Type> {
        use syntax::ast::{Expression, Literal};
        match expression {
            Expression::Literal { literal, .. } => match literal {
                Literal::Integer { .. } => Some(Type::int()),
                Literal::Float { .. } => Some(Type::Simple(SimpleKind::Float64)),
                Literal::Boolean(_) => Some(Type::bool()),
                Literal::String { .. } => Some(Type::string()),
                Literal::Char(_) => Some(Type::Simple(SimpleKind::Rune)),
                _ => None,
            },
            Expression::Unary { expression, .. } => self.type_from_literal_expression(expression),
            _ => None,
        }
    }

    pub(crate) fn instantiate(&mut self, ty: &Type) -> (Type, SubstitutionMap) {
        match ty {
            Type::Forall { vars, body } => {
                let map: SubstitutionMap = vars
                    .iter()
                    .map(|name| {
                        let id = self.env.fresh();
                        let fresh_var = Type::Var {
                            id,
                            hint: Some(name.clone()),
                        };
                        (name.clone(), fresh_var)
                    })
                    .collect();

                (substitute(body, &map), map)
            }
            _ => (ty.clone(), SubstitutionMap::default()),
        }
    }
}

use crate::declare::{Declarer, RegisteredPackage, RegistrationFile};
use crate::infer::core::context::InferCtx;
use crate::infer::core::context::file_obligations::FileObligations;
use crate::infer::rules::const_cycles::check_const_cycles;
use crate::infer::rules::position::Position;
use crate::input::Cancellation;
use crate::model::store::Store;
use crate::settle::constant_values;
use crate::settle::freeze::FreezeFolder;
use crate::settle::unresolved::settle_constant_types;
use crate::settle::value_uses::finalize_value_uses;
use crate::task::state::InferredFile;
use crate::task::{FileContext, TaskState};
use syntax::ast::Expression;

pub(crate) fn install_inferred_files(store: &mut Store, inferred_files: Vec<InferredFile>) {
    for inferred_file in inferred_files {
        let package_id = store
            .get_file(inferred_file.id)
            .expect("inferred file must remain in the store")
            .package_id
            .clone();
        settle_constant_types(store, &package_id, &inferred_file.items);
        *store
            .file_items_mut(inferred_file.id)
            .expect("inferred file must remain in the store") = inferred_file.items;
    }
}

/// Infer one registered package and install its typed ASTs.
pub fn infer_package(state: &mut TaskState, store: &mut Store, package: RegisteredPackage) {
    let package_id = package.id.clone();
    let inferred_files = infer_registered_package(state, store, package, &Cancellation::default());
    install_inferred_files(store, inferred_files);
    constant_values::evaluate_package_constants(store, &package_id);
}

pub(crate) fn infer_registered_package(
    state: &mut TaskState,
    store: &Store,
    package: RegisteredPackage,
    cancellation: &Cancellation,
) -> Vec<InferredFile> {
    let package_id = package.id;
    let (files, typedefs): (Vec<_>, Vec<_>) = package.files.into_iter().partition(|file| {
        !store
            .get_file(file.id)
            .expect("registered file must remain in the store")
            .is_d_lis()
    });
    let items_per_file: Vec<&[Expression]> = files.iter().map(|f| f.items.as_slice()).collect();
    check_const_cycles(state, &items_per_file);

    let mut inferred: Vec<_> = files
        .into_iter()
        .map(|file| infer_file(InferCtx::new(state, store), &package_id, file, cancellation))
        .collect();
    inferred.extend(
        typedefs
            .into_iter()
            .map(|file: RegistrationFile| InferredFile {
                id: file.id,
                items: file.items,
            }),
    );
    inferred
}

fn infer_file(
    mut ctx: InferCtx<'_>,
    package_id: &str,
    file: RegistrationFile,
    cancellation: &Cancellation,
) -> InferredFile {
    let file_id = file.id;
    let imports = file.imports;

    ctx.with_file_context(
        FileContext::Standard {
            package_id,
            file_id,
            imports: &imports,
        },
        |context| {
            context.check_definition_package_collisions(&file.items, &imports);

            let inferred_items: Vec<_> = file
                .items
                .into_iter()
                .take_while(|_| !cancellation.is_cancelled())
                .map(|item| context.infer_root_expression(item, Position::Statement))
                .collect();

            context.check_reference_sibling_aliasing(&inferred_items);
            context.check_map_bracket_reads(&inferred_items);
            let FileObligations {
                branch_subsumptions,
                select_exhaustiveness,
                statement_tails,
            } = context.file_checks.discharge();
            context.resolve_branch_subsumptions(branch_subsumptions);
            context.resolve_select_exhaustiveness(select_exhaustiveness);
            context.resolve_statement_tails(statement_tails);

            let frozen_items = {
                let store = context.store;
                let state = &mut *context.state;
                let mut folder = FreezeFolder::in_package(&state.env, store, package_id);
                folder.freeze_facts(&mut state.facts);
                let items = folder.freeze_items(inferred_items);
                if folder.mentions_unspellable_type() {
                    state.facts.mark_unspellable_types(file_id);
                }
                items
            };
            context.check_instantiation_bounds(&frozen_items);
            finalize_value_uses(context, &frozen_items, file_id);

            InferredFile {
                id: file_id,
                items: frozen_items,
            }
        },
    )
}

pub fn finalize_registration(state: &mut TaskState, store: &mut Store) {
    Declarer::new(state).finalize_declarations(store);
}

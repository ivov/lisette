use crate::declare::const_cycles::check_const_cycles;
use crate::declare::{DeclarationFile, DeclaredPackage};
use crate::infer::core::context::InferCtx;
use crate::infer::core::context::file_obligations::FileObligations;
use crate::infer::core::position::Position;
use crate::input::Cancellation;
use crate::model::store::Store;
use crate::settle::constant_values;
use crate::settle::freeze::FreezeFolder;
use crate::settle::go_container_copies::check_go_container_copies;
use crate::settle::map_reads::check_map_bracket_reads;
use crate::settle::sibling_aliasing::check_reference_sibling_aliasing;
use crate::settle::unresolved::copy_constant_types_to_definitions;
use crate::settle::value_uses::check_value_uses;
use crate::task::state::InferredFile;
use crate::task::{FileContext, TaskState};
use syntax::ast::Expression;

pub(super) fn install_inferred_files(store: &mut Store, inferred_files: Vec<InferredFile>) {
    for inferred_file in inferred_files {
        let package_id = store
            .get_file(inferred_file.id)
            .expect("inferred file must remain in the store")
            .package_id
            .clone();
        copy_constant_types_to_definitions(store, &package_id, &inferred_file.items);
        *store
            .file_items_mut(inferred_file.id)
            .expect("inferred file must remain in the store") = inferred_file.items;
    }
}

pub fn infer_package(state: &mut TaskState, store: &mut Store, package: DeclaredPackage) {
    let package_id = package.id.clone();
    let inferred_files = infer_declared_package(state, store, package, &Cancellation::default());
    install_inferred_files(store, inferred_files);
    constant_values::evaluate_package_constants(store, &package_id);
}

pub(super) fn infer_declared_package(
    state: &mut TaskState,
    store: &Store,
    package: DeclaredPackage,
    cancellation: &Cancellation,
) -> Vec<InferredFile> {
    let package_id = package.id;
    let (files, typedefs): (Vec<_>, Vec<_>) = package.files.into_iter().partition(|file| {
        !store
            .get_file(file.id)
            .expect("declared file must remain in the store")
            .is_d_lis()
    });

    let items_per_file: Vec<&[Expression]> = files.iter().map(|f| f.items.as_slice()).collect();
    check_const_cycles(state, store, &items_per_file);

    let mut inferred: Vec<_> = files
        .into_iter()
        .map(|file| infer_file(InferCtx::new(state, store), &package_id, file, cancellation))
        .collect();
    inferred.extend(
        typedefs
            .into_iter()
            .map(|file: DeclarationFile| InferredFile {
                id: file.id,
                items: file.items,
            }),
    );
    inferred
}

fn infer_file(
    mut ctx: InferCtx<'_>,
    package_id: &str,
    file: DeclarationFile,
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
            let first_binding = context.state.facts.binding_count();
            context.check_definitions_shadow_imports(&file.items, &imports);

            let inferred_items: Vec<_> = file
                .items
                .into_iter()
                .take_while(|_| !cancellation.is_cancelled())
                .map(|item| context.infer_root_expression(item, Position::Statement))
                .collect();

            check_reference_sibling_aliasing(context, &inferred_items);
            let FileObligations {
                branch_obligations,
                select_exhaustiveness,
                statement_tails,
                map_reads,
            } = context.file_obligations.discharge();
            check_map_bracket_reads(context, map_reads);
            context.check_branch_obligations(branch_obligations);
            context.check_select_exhaustiveness(select_exhaustiveness);
            context.check_statement_tails(statement_tails);

            let frozen_items = {
                let store = context.store;
                let state = &mut *context.state;
                let mut folder = FreezeFolder::in_package(&state.env, store, package_id);
                folder.freeze_facts(&mut state.facts, first_binding);
                let items = folder.freeze_items(inferred_items);
                if folder.mentions_unspellable_type() {
                    state.facts.mark_file_with_unspellable_types(file_id);
                }
                items
            };

            check_value_uses(context, &frozen_items, file_id);
            check_go_container_copies(context, &frozen_items);

            InferredFile {
                id: file_id,
                items: frozen_items,
            }
        },
    )
}

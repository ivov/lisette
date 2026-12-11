use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::package_names::PackageNames;
use crate::lookup::state::imports::ImportPlan;
use crate::lowering::planner::collectors::{
    collect_escape_remap, collect_generic_names, collect_generic_renames,
    collect_omitted_make_functions, collect_private_type_names,
};
use crate::lowering::planner::collisions::NameCollector;
use crate::target::names::go_name;
use diagnostics::LisetteDiagnostic;
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use syntax::program::File;

pub(in crate::lowering) struct PackagePlan<'a> {
    pub(in crate::lowering) package_name: String,
    pub(in crate::lowering) names: PackageNames,
    pub(in crate::lowering) collision_diagnostics: Vec<LisetteDiagnostic>,
    pub(in crate::lowering) files: Vec<FilePlan<'a>>,
}

pub(in crate::lowering) struct FilePlan<'a> {
    pub(in crate::lowering) file: &'a File,
    pub(in crate::lowering) imports: ImportPlan,
}

pub(in crate::lowering) fn build_package_plan<'a, 'f>(
    facts: EmitFacts<'a>,
    files: &[&'f File],
) -> (EmitFacts<'a>, PackagePlan<'f>) {
    let file_plans: Vec<_> = files
        .iter()
        .map(|file| FilePlan {
            file,
            imports: ImportPlan::build(file, &facts),
        })
        .collect();

    let (facts, names, collision_diagnostics) = resolve_package_names(facts, files, &file_plans);

    let package_id = facts.current_package();
    let package_name = if facts.is_entry_package(package_id) {
        facts.entry_package_name().to_string()
    } else {
        go_name::sanitize_package_name(go_name::go_package_name(package_id)).into_owned()
    };

    let plan = PackagePlan {
        package_name,
        names,
        collision_diagnostics,
        files: file_plans,
    };
    (facts, plan)
}

fn resolve_package_names<'a>(
    facts: EmitFacts<'a>,
    files: &[&File],
    file_plans: &[FilePlan<'_>],
) -> (EmitFacts<'a>, PackageNames, Vec<LisetteDiagnostic>) {
    let import_qualifiers: Vec<(String, Span)> = file_plans
        .iter()
        .flat_map(|plan| {
            plan.imports
                .used_qualifiers(|key| facts.is_unused_import(key))
        })
        .collect();

    let qualifier_names: FxHashSet<String> = file_plans
        .iter()
        .flat_map(|plan| plan.imports.qualifiers())
        .collect();

    let mut names = PackageNames::default();
    names.set_omitted_make_functions(collect_omitted_make_functions(&facts, files));

    let fixed_names = NameCollector {
        facts: &facts,
        names: &names,
    }
    .collect_fixed_names(files);
    names.set_block_names(fixed_names, qualifier_names.clone());
    let private_types = collect_private_type_names(&facts, &names, files);
    let facts = facts.with_unexported_types(private_types.types);
    names.set_unexported_type_names(private_types.names);

    let fixed_names = NameCollector {
        facts: &facts,
        names: &names,
    }
    .collect_fixed_names(files);
    names.set_block_names(fixed_names, qualifier_names.clone());
    let escape_remap = collect_escape_remap(&names, files);
    names.set_escape_remap(escape_remap);
    let collected = NameCollector {
        facts: &facts,
        names: &names,
    }
    .collect_names(files);

    names.set_block_names(collected.declared_names(), qualifier_names);
    let generic_names = collect_generic_names(files);
    let generic_renames = collect_generic_renames(&names, &generic_names);
    names.set_generic_names(&generic_names, generic_renames);
    let collision_diagnostics = NameCollector {
        facts: &facts,
        names: &names,
    }
    .name_collision_diagnostics(files, collected, &import_qualifiers);

    (facts, names, collision_diagnostics)
}

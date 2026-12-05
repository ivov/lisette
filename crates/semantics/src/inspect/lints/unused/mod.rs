mod expressions;
mod type_parameters;

use diagnostics::LisetteDiagnostic;

use crate::model::facts::Selections;
use crate::model::store::Store;

use crate::inspect::sorted_source_files;
use crate::model::map_above_threshold;

pub(crate) fn run_all(store: &Store, selections: &Selections) -> Vec<LisetteDiagnostic> {
    let files = sorted_source_files(store);
    map_above_threshold::<_, _, _, Vec<_>>(files.len(), &files, |(package, file)| {
        let mut local = Vec::new();
        type_parameters::run(&file.items, &mut local);
        expressions::run(&file.items, &package.id, store, selections, &mut local);
        local
    })
    .into_iter()
    .flatten()
    .collect()
}

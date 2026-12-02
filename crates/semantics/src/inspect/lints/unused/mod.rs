mod expressions;
mod type_parameters;

use diagnostics::LisetteDiagnostic;
use rayon::prelude::*;

use crate::model::facts::Selections;
use crate::model::store::Store;

use crate::inspect::sorted_source_files;
use crate::model::PARALLEL_THRESHOLD;

pub(crate) fn run_all(store: &Store, selections: &Selections) -> Vec<LisetteDiagnostic> {
    let work = sorted_source_files(store);

    if work.len() < PARALLEL_THRESHOLD {
        let mut local = Vec::new();
        for (package, file) in &work {
            type_parameters::run(&file.items, &mut local);
            expressions::run(&file.items, &package.id, store, selections, &mut local);
        }
        return local;
    }

    let locals: Vec<Vec<LisetteDiagnostic>> = work
        .par_iter()
        .map(|(package, file)| {
            let mut local = Vec::new();
            type_parameters::run(&file.items, &mut local);
            expressions::run(&file.items, &package.id, store, selections, &mut local);
            local
        })
        .collect();

    locals.into_iter().flatten().collect()
}

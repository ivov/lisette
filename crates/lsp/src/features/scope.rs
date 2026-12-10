use rustc_hash::FxHashMap;
use syntax::program::File;
use syntax::types::Type;

use crate::protocol::position::cursor_offset;
use crate::protocol::position::offset_in_span;
use crate::workspace::snapshot::AnalysisSnapshot;

pub(crate) fn visible_bindings(
    file: &File,
    offset: u32,
    snapshot: &AnalysisSnapshot,
) -> FxHashMap<String, Type> {
    let scope_offset = cursor_offset(&file.source, offset)
        .or_else(|| {
            (offset as usize == file.source.len())
                .then(|| file.source.trim_end().char_indices().next_back())
                .flatten()
                .filter(|(_, c)| *c != '}')
                .map(|(index, _)| index as u32)
        })
        .unwrap_or(offset);
    let mut innermost: FxHashMap<&str, (u32, &Type)> = FxHashMap::default();
    for binding in snapshot.bindings_in_file(file.id) {
        let Some(scope) = binding.scope else {
            continue;
        };
        if !offset_in_span(scope_offset, &scope) || scope.byte_offset >= offset {
            continue;
        }
        if innermost
            .get(binding.name.as_str())
            .is_none_or(|(start, _)| scope.byte_offset >= *start)
        {
            innermost.insert(binding.name.as_str(), (scope.byte_offset, &binding.ty));
        }
    }
    innermost
        .into_iter()
        .map(|(name, (_, ty))| (name.to_string(), ty.clone()))
        .collect()
}

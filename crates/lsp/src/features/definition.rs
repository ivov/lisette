use crate::features::symbol::resolve_symbol;
use crate::protocol::RpcResult;
use crate::protocol::*;
use crate::workspace::state::SharedState;

use syntax::ast::{Expression, Span};
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};

use crate::workspace::snapshot::AnalysisSnapshot;

pub(crate) fn get_root_expression(expression: &Expression) -> &Expression {
    let mut current = expression;
    while let Expression::DotAccess { expression, .. } = current {
        current = expression;
    }
    current
}

pub(crate) fn is_generated_typedef_span(snapshot: &AnalysisSnapshot, span: &Span) -> bool {
    let generated_package = snapshot
        .files()
        .get(&span.file_id)
        .is_some_and(|f| is_go_import(&f.package_id) || f.package_id == PRELUDE_PACKAGE_ID);
    generated_package
        || snapshot.source(span.file_id).is_some_and(|source| {
            source
                .uri
                .to_file_path()
                .is_ok_and(|path| deps::is_generated_typedef_path(&path))
        })
}

pub(crate) fn goto_definition(
    state: &SharedState,
    params: GotoDefinitionParams,
) -> RpcResult<Option<GotoDefinitionResponse>> {
    let uri = &params.text_document_position_params.text_document.uri;
    let position = params.text_document_position_params.position;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(cursor) = snapshot.position(uri, position) else {
        return Ok(None);
    };
    Ok(resolve_symbol(&snapshot, &cursor)
        .and_then(|symbol| location_for(symbol.definition_span, &snapshot))
        .map(GotoDefinitionResponse::Scalar))
}

pub(crate) fn location_for(span: Span, snapshot: &AnalysisSnapshot) -> Option<Location> {
    if span.is_dummy() {
        return None;
    }

    if let Some(target_file) = snapshot.files().get(&span.file_id) {
        let end = (span.byte_offset as usize).saturating_add(span.byte_length as usize);
        if end > target_file.source.len() {
            return None;
        }
    }

    if let Some(path) = snapshot.typedef_path(span.file_id)
        && !path.exists()
    {
        return None;
    }

    let target = snapshot.source(span.file_id)?;
    Some(Location {
        uri: target.uri.clone(),
        range: target.line_index.span_to_range(span),
    })
}

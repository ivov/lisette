use crate::protocol::RpcResult;
use crate::protocol::position::ranges_overlap;
use crate::protocol::*;
use crate::workspace::analysis::convert_diagnostic;
use crate::workspace::state::SharedState;
use std::collections::HashMap;

pub(crate) fn code_action(
    state: &SharedState,
    params: CodeActionParams,
) -> RpcResult<Option<CodeActionResponse>> {
    let uri = &params.text_document.uri;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(document) = snapshot.document(uri) else {
        return Ok(None);
    };
    let file_id = document.file_id;
    let line_index = document.line_index;

    let mut actions: Vec<CodeActionOrCommand> = Vec::new();

    for diagnostic in snapshot.analysis.diagnostics().iter() {
        if diagnostic.file_id() != Some(file_id) {
            continue;
        }
        let Some(fix) = diagnostic.suggested_fix() else {
            continue;
        };

        let lsp_diagnostic = convert_diagnostic(diagnostic, line_index, None);
        if !ranges_overlap(params.range, lsp_diagnostic.range) {
            continue;
        }

        let text_edits: Vec<TextEdit> = fix
            .edits()
            .map(|edit| TextEdit {
                range: line_index.span_to_range(edit.span()),
                new_text: edit.content().to_string(),
            })
            .collect();

        let mut changes = HashMap::new();
        changes.insert(uri.clone(), text_edits);

        actions.push(CodeActionOrCommand::CodeAction(Box::new(CodeAction {
            title: fix.message().to_string(),
            kind: Some(CodeActionKind::QUICKFIX),
            diagnostics: Some(vec![lsp_diagnostic]),
            edit: Some(WorkspaceEdit {
                changes: Some(changes),
                ..Default::default()
            }),
            is_preferred: Some(true),
            ..Default::default()
        })));
    }

    if actions.is_empty() {
        return Ok(None);
    }

    Ok(Some(actions))
}

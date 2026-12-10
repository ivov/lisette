use crate::protocol::*;
use crate::workspace::state::SharedState;

pub(crate) enum Formatting {
    Edits(Vec<TextEdit>),
    Unchanged,
    Unparsable,
}

pub(crate) fn formatting(state: &SharedState, params: DocumentFormattingParams) -> Formatting {
    let uri = &params.text_document.uri;
    let (source, end_position) = {
        let workspace = state.workspace();
        let documents = &workspace.documents;
        let Some(doc) = documents.get(uri) else {
            return Formatting::Unchanged;
        };
        let end = doc
            .line_index()
            .offset_to_position(doc.content().len() as u32);
        (doc.content().to_string(), end)
    };

    let Ok(formatted) = format::format_source(&source) else {
        return Formatting::Unparsable;
    };

    if formatted == source {
        return Formatting::Unchanged;
    }

    Formatting::Edits(vec![TextEdit {
        range: Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: end_position,
        },
        new_text: formatted,
    }])
}

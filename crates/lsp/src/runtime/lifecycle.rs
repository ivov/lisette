use crate::protocol::RpcResult;
use crate::protocol::*;
use crate::runtime::server::Backend;
use std::sync::atomic::Ordering;

pub(crate) fn initialize(
    backend: &Backend,
    params: InitializeParams,
) -> RpcResult<InitializeResult> {
    backend.watch_registration_supported.store(
        params
            .capabilities
            .pointer("/workspace/didChangeWatchedFiles/dynamicRegistration")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        Ordering::Relaxed,
    );
    backend.insert_replace_support.store(
        params
            .capabilities
            .pointer("/textDocument/completion/completionItem/insertReplaceSupport")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        Ordering::Relaxed,
    );

    deps::ensure_stdlib_extracted(deps::Target::host());
    deps::ensure_prelude_extracted();

    Ok(InitializeResult {
        capabilities: ServerCapabilities {
            text_document_sync: Some(TextDocumentSyncCapability::Options(serde_json::json!({
                "openClose": true,
                "change": TextDocumentSyncKind::FULL,
                "save": true,
            }))),
            document_formatting_provider: Some(OneOf::Left(true)),
            hover_provider: Some(HoverProviderCapability::Simple(true)),
            inlay_hint_provider: Some(OneOf::Left(true)),
            definition_provider: Some(OneOf::Left(true)),
            document_symbol_provider: Some(OneOf::Left(true)),
            references_provider: Some(OneOf::Left(true)),
            code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
            rename_provider: Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
            })),
            completion_provider: Some(CompletionOptions {
                trigger_characters: Some(vec![".".to_string(), "#".to_string(), "[".to_string()]),
                ..Default::default()
            }),
            signature_help_provider: Some(SignatureHelpOptions {
                work_done_progress: None,
                trigger_characters: Some(vec!["(".to_string(), ",".to_string()]),
                retrigger_characters: None,
            }),
            ..Default::default()
        },
        ..Default::default()
    })
}

pub(crate) fn initialized(backend: &Backend, _: InitializedParams) {
    if backend
        .watch_registration_supported
        .swap(false, Ordering::Relaxed)
    {
        backend.client.register_file_watchers();
    }
    backend
        .client
        .log_message(MessageType::INFO, "Lisette LSP initialized");
}

pub(crate) fn did_open(backend: &Backend, params: DidOpenTextDocumentParams) {
    backend.shared_state.open_document(
        params.text_document.uri,
        params.text_document.text,
        params.text_document.version,
    );
}

pub(crate) fn did_change(backend: &Backend, params: DidChangeTextDocumentParams) {
    let uri = params.text_document.uri;
    if let Some(change) = params.content_changes.into_iter().last() {
        backend
            .shared_state
            .change_document(uri, change.text, params.text_document.version);
    }
}

pub(crate) fn did_save(backend: &Backend, params: DidSaveTextDocumentParams) {
    backend
        .shared_state
        .save_document(&params.text_document.uri);
}

pub(crate) fn did_change_watched_files(backend: &Backend, params: DidChangeWatchedFilesParams) {
    backend.shared_state.watched_files_changed(params.changes);
}

pub(crate) fn did_change_configuration(backend: &Backend, _: DidChangeConfigurationParams) {
    backend.shared_state.refresh_from_disk(true);
}

pub(crate) fn did_close(backend: &Backend, params: DidCloseTextDocumentParams) {
    backend
        .shared_state
        .close_document(&params.text_document.uri);
    backend
        .client
        .publish_diagnostics(params.text_document.uri, vec![], None);
}

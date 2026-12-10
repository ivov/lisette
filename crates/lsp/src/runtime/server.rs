use std::borrow::Cow;
use std::io::{self, BufReader, Read, Write};
use std::mem;
use std::ops::Deref;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};

use deps::BindgenSetup;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::features::code_action;
use crate::features::completion;
use crate::features::definition;
use crate::features::formatting;
use crate::features::formatting::Formatting;
use crate::features::hover;
use crate::features::inlay_hints;
use crate::features::references;
use crate::features::rename;
use crate::features::signature_help;
use crate::features::symbol;
use crate::protocol::*;
use crate::runtime::cancellation::CancellationToken;
use crate::runtime::lifecycle;
use crate::runtime::scheduler::{Request, Work};
use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::state::SharedState;

pub(crate) struct Backend {
    pub(crate) shared_state: Arc<SharedState>,
    pub(crate) client: Client,
}

impl Deref for Backend {
    type Target = SharedState;
    fn deref(&self) -> &SharedState {
        &self.shared_state
    }
}

impl Backend {
    pub(crate) fn new(client: Client, bindgen_setup: Option<Arc<dyn BindgenSetup>>) -> Self {
        Self {
            shared_state: Arc::new(SharedState::new(bindgen_setup)),
            client,
        }
    }

    fn start_workers(&self) -> Vec<JoinHandle<()>> {
        (0..2)
            .map(|_| {
                let backend = Backend {
                    shared_state: Arc::clone(&self.shared_state),
                    client: self.client.clone(),
                };
                thread::spawn(move || backend.run_worker())
            })
            .collect()
    }

    fn cancel_request(&self, id: RequestId) {
        if self.scheduler.cancel(&id) {
            self.client.respond(id, Err(Error::cancelled()));
        }
    }

    fn stop_workers(&self) {
        self.workspace_mut().cancel_diagnostics();
        for id in self.scheduler.stop() {
            self.client.respond(id, Err(Error::cancelled()));
        }
    }

    fn run_worker(&self) {
        while let Some(work) = self.scheduler.next_work() {
            match work {
                Work::Request(request) => self.run_request(request),
                Work::Diagnostics(key, token) => self.run_scheduled_diagnostics(&key, &token),
            }
        }
    }

    fn run_request(&self, mut request: Request) {
        if request.token.is_cancelled() {
            return;
        }
        let response = if self.workspace().generation() != request.generation {
            Err(Error::content_modified())
        } else {
            self.dispatch(request.method, mem::take(&mut request.params))
        };
        self.finish_request(request, response);
    }

    pub(crate) fn dispatch(&self, method: Method, params: Value) -> RpcResult<Value> {
        catch_unwind(AssertUnwindSafe(|| route(self, method, params)))
            .unwrap_or_else(|_| Err(Error::internal("Request handler panicked")))
    }

    pub(crate) fn run_scheduled_diagnostics(&self, key: &AnalysisKey, token: &CancellationToken) {
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.diagnose(key, token, |uri, diagnostics, version| {
                self.client.publish_diagnostics(uri, diagnostics, version);
            });
        }));
        if result.is_err() {
            self.client
                .log_message(MessageType::WARNING, "Diagnostics handler panicked");
        }
        self.workspace_mut().finish_diagnostics(key, token);
    }

    fn finish_request(&self, request: Request, response: RpcResult<Value>) {
        let workspace = self.workspace();
        if !self.scheduler.complete(&request) {
            return;
        }
        let response = if workspace.generation() != request.generation {
            Err(Error::content_modified())
        } else {
            response
        };
        self.client.respond(request.id, response);
    }
}

pub fn serve<R, W>(reader: R, writer: W, bindgen_setup: Option<Arc<dyn BindgenSetup>>) -> i32
where
    R: Read,
    W: Write + Send + 'static,
{
    let (sender, outbound) = mpsc::channel();
    let backend = Backend::new(Client::new(sender.clone()), bindgen_setup);
    let workers = backend.start_workers();

    let writer_thread = thread::spawn(move || -> io::Result<()> {
        let mut writer = writer;
        while let Ok(message) = outbound.recv() {
            write_message(&mut writer, &message)?;
        }
        writer.flush()
    });

    let mut reader = BufReader::new(reader);
    let mut shutdown_received = false;
    let exit_code = loop {
        let message = match read_message(&mut reader) {
            Ok(Some(message)) => message,
            Ok(None) => break 0,
            Err(_) => break 1,
        };

        let Some(name) = message.get("method").and_then(Value::as_str) else {
            if message.get("result").is_some() || message.get("error").is_some() {
                backend.client.handle_response(&message);
                continue;
            }
            if let Some(id) = message.get("id").cloned() {
                send_error(&sender, id, Error::invalid_request("Request has no method"));
            }
            continue;
        };
        let id = message.get("id").cloned();
        let params = message.get("params").cloned().unwrap_or(Value::Null);

        let method = Method::parse(name);

        if method == Some(Method::Exit) {
            break if shutdown_received { 0 } else { 1 };
        }

        if method == Some(Method::CancelRequest) {
            if let Some(id) = params.get("id")
                && let Ok(id) = serde_json::from_value(id.clone())
            {
                backend.cancel_request(id);
            }
            continue;
        }

        if shutdown_received {
            if let Some(id) = id {
                send_error(&sender, id, Error::invalid_request("Server has shut down"));
            }
            continue;
        }

        let Some(method) = method else {
            if let Some(id) = id {
                send_error(&sender, id, Error::method_not_found(name));
            }
            continue;
        };

        if method.is_semantic() {
            if let Some(id) = id {
                match serde_json::from_value::<RequestId>(id.clone()) {
                    Ok(id) => backend.scheduler.request(
                        id,
                        method,
                        params,
                        backend.workspace().generation(),
                    ),
                    Err(_) => send_error(&sender, id, Error::invalid_request("Invalid request ID")),
                }
            }
            continue;
        }

        let response = backend.dispatch(method, params);
        if method == Method::Shutdown && response.is_ok() {
            shutdown_received = true;
            backend.stop_workers();
        }

        if let Some(id) = id {
            backend.client.reply(id, response);
        }
    };

    backend.stop_workers();
    for worker in workers {
        let _ = worker.join();
    }
    drop(backend);
    drop(sender);
    let _ = writer_thread.join();
    exit_code
}

fn route(backend: &Backend, method: Method, params: Value) -> RpcResult<Value> {
    macro_rules! request {
        ($handler:path, $params:ty) => {{
            let params = parse_params::<$params>(params)?;
            to_value($handler(backend, params)?)
        }};
    }
    macro_rules! notification {
        ($handler:path, $params:ty) => {{
            let params = parse_params::<$params>(params)?;
            $handler(backend, params);
            Ok(Value::Null)
        }};
    }

    match method {
        Method::Initialize => request!(lifecycle::initialize, InitializeParams),
        Method::Initialized => notification!(lifecycle::initialized, InitializedParams),
        Method::DidOpen => notification!(lifecycle::did_open, DidOpenTextDocumentParams),
        Method::DidChange => notification!(lifecycle::did_change, DidChangeTextDocumentParams),
        Method::DidSave => notification!(lifecycle::did_save, DidSaveTextDocumentParams),
        Method::DidClose => notification!(lifecycle::did_close, DidCloseTextDocumentParams),
        Method::DidChangeWatchedFiles => notification!(
            lifecycle::did_change_watched_files,
            DidChangeWatchedFilesParams
        ),
        Method::DidChangeConfiguration => notification!(
            lifecycle::did_change_configuration,
            DidChangeConfigurationParams
        ),
        Method::Formatting => {
            let params = parse_params::<DocumentFormattingParams>(params)?;
            to_value(format_document(backend, params))
        }
        Method::Hover => request!(hover::hover, HoverParams),
        Method::InlayHint => request!(inlay_hints::inlay_hint, InlayHintParams),
        Method::Definition => request!(definition::goto_definition, GotoDefinitionParams),
        Method::DocumentSymbol => request!(symbol::document_symbol, DocumentSymbolParams),
        Method::References => request!(references::references, ReferenceParams),
        Method::PrepareRename => {
            request!(rename::prepare_rename, TextDocumentPositionParams)
        }
        Method::Rename => request!(rename::rename, RenameParams),
        Method::CodeAction => request!(code_action::code_action, CodeActionParams),
        Method::Completion => request!(completion::completion, CompletionParams),
        Method::SignatureHelp => request!(signature_help::signature_help, SignatureHelpParams),
        Method::Shutdown => to_value(()),
        Method::Exit | Method::CancelRequest => Ok(Value::Null),
    }
}

fn format_document(backend: &Backend, params: DocumentFormattingParams) -> Option<Vec<TextEdit>> {
    match formatting::formatting(backend, params) {
        Formatting::Edits(edits) => Some(edits),
        Formatting::Unchanged => None,
        Formatting::Unparsable => {
            backend
                .client
                .log_message(MessageType::WARNING, "Cannot format: file has parse errors");
            None
        }
    }
}

fn parse_params<T: DeserializeOwned>(params: Value) -> RpcResult<T> {
    serde_json::from_value(params).map_err(|error| Error::invalid_params(error.to_string()))
}

fn to_value(value: impl Serialize) -> RpcResult<Value> {
    serde_json::to_value(value).map_err(|error| Error {
        code: -32603,
        message: Cow::Owned(error.to_string()),
        data: None,
    })
}

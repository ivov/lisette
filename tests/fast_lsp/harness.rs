use std::collections::VecDeque;
use std::io::{BufReader, PipeWriter};
use std::mem;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

use lisette_lsp::Session;
use lisette_lsp::protocol::*;
use lisette_lsp::serve;
use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::sync::OnceLock;

/// A test client for communicating with the LSP server.
pub struct TestClient {
    transport: Transport,
    next_id: i64,
    buffered: Vec<Value>,
}

enum Transport {
    InProcess {
        session: Session,
        inbox: VecDeque<Value>,
    },
    Threaded {
        incoming: mpsc::Receiver<Value>,
        writer: PipeWriter,
        exit_code: thread::JoinHandle<i32>,
    },
}

impl Default for TestClient {
    fn default() -> Self {
        Self::new()
    }
}

fn init_test_typedef_home() {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = env::temp_dir().join(format!("lisette-lsp-test-home-{}", process::id()));
        fs::create_dir_all(&dir).expect("create test home dir");
        deps::set_typedef_home(dir.clone());
        dir
    });
}

impl TestClient {
    pub fn new() -> Self {
        init_test_typedef_home();
        Self {
            transport: Transport::InProcess {
                session: Session::new(),
                inbox: VecDeque::new(),
            },
            next_id: 1,
            buffered: Vec::new(),
        }
    }

    pub fn threaded() -> Self {
        Self::with_bindgen_setup(None)
    }

    pub fn with_bindgen_setup(setup: Option<Arc<dyn deps::BindgenSetup>>) -> Self {
        init_test_typedef_home();

        let (server_read, client_write) = io::pipe().expect("create client-to-server pipe");
        let (client_read, server_write) = io::pipe().expect("create server-to-client pipe");

        let exit_code = thread::spawn(move || serve(server_read, server_write, setup));

        let (sender, incoming) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(client_read);
            while let Ok(Some(message)) = read_message(&mut reader) {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });

        Self {
            transport: Transport::Threaded {
                incoming,
                writer: client_write,
                exit_code,
            },
            next_id: 1,
            buffered: Vec::new(),
        }
    }

    fn send(&mut self, message: &Value) {
        match &mut self.transport {
            Transport::InProcess { session, inbox } => inbox.extend(session.handle(message)),
            Transport::Threaded { writer, .. } => write_message(writer, message).unwrap(),
        }
    }

    fn receive(&mut self, timeout: Duration) -> Option<Value> {
        match &mut self.transport {
            Transport::InProcess { inbox, .. } => inbox.pop_front(),
            Transport::Threaded { incoming, .. } => incoming.recv_timeout(timeout).ok(),
        }
    }

    fn try_request<T: for<'de> Deserialize<'de>>(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<T, String> {
        let id = self.next_id;
        self.next_id += 1;

        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));

        loop {
            let msg = self
                .receive(Duration::from_secs(60))
                .expect("server closed the connection before responding");
            if msg.get("id") == Some(&json!(id)) {
                if let Some(error) = msg.get("error") {
                    return Err(error["message"].as_str().unwrap_or_default().to_owned());
                }
                return Ok(serde_json::from_value(
                    msg.get("result").cloned().unwrap_or(Value::Null),
                )
                .unwrap());
            }
            self.buffered.push(msg);
        }
    }

    fn request<T: for<'de> Deserialize<'de>>(&mut self, method: &str, params: Value) -> T {
        match self.try_request(method, params) {
            Ok(result) => result,
            Err(error) => panic!("{method} request failed: {error}"),
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    pub fn send_request(&mut self, id: Value, method: &str, params: Value) {
        self.send(&json!({
            "jsonrpc": "2.0", "id": id, "method": method, "params": params
        }));
    }

    pub fn receive_response(&mut self, id: &Value) -> Value {
        if let Some(message) = self.take_response(id) {
            return message;
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let message = self
                .receive(deadline.saturating_duration_since(Instant::now()))
                .expect("server did not respond");
            if message.get("id") == Some(id) && message.get("method").is_none() {
                return message;
            }
            self.buffered.push(message);
        }
    }

    pub fn cancel(&mut self, id: Value) {
        self.notify("$/cancelRequest", json!({ "id": id }));
    }

    pub fn has_diagnostics_for_version(&self, uri: &str, version: i32) -> bool {
        self.buffered.iter().any(|message| {
            as_publish_diagnostics(message).is_some_and(|diagnostics| {
                diagnostics.uri.as_str() == uri && diagnostics.version == Some(version)
            })
        })
    }

    pub fn collect_messages(&mut self, duration: Duration) -> Vec<Value> {
        let mut messages = mem::take(&mut self.buffered);
        let deadline = Instant::now() + duration;
        while let Some(message) = self.receive(deadline.saturating_duration_since(Instant::now())) {
            messages.push(message);
        }
        messages
    }

    pub fn take_server_request(&mut self, method: &str) -> Option<Value> {
        let index = self.buffered.iter().position(|message| {
            message.get("method").and_then(Value::as_str) == Some(method)
                && message.get("id").is_some()
        })?;
        Some(self.buffered.remove(index))
    }

    pub fn reply_to_server_request(&mut self, id: Value, error: Option<Value>) {
        let message = match error {
            Some(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
            None => json!({"jsonrpc": "2.0", "id": id, "result": null}),
        };
        self.send(&message);
    }

    pub fn take_response(&mut self, id: &Value) -> Option<Value> {
        let index = self
            .buffered
            .iter()
            .position(|message| message.get("id") == Some(id) && message.get("method").is_none())?;
        Some(self.buffered.remove(index))
    }

    pub fn initialize(&mut self) -> InitializeResult {
        self.initialize_with_capabilities(json!({}))
    }

    pub fn initialize_with_capabilities(&mut self, capabilities: Value) -> InitializeResult {
        let result = self.request(
            "initialize",
            json!({"processId": null, "capabilities": capabilities, "rootUri": null}),
        );
        self.notify("initialized", json!({}));
        result
    }

    pub fn initialize_with_root(&mut self, root: &Path) -> InitializeResult {
        let root_uri = Url::from_file_path(root).unwrap().to_string();
        let result = self.request(
            "initialize",
            json!({"processId": null, "capabilities": {}, "rootUri": root_uri}),
        );
        self.notify("initialized", json!({}));
        result
    }

    pub fn await_diagnostics(&mut self) -> Vec<Diagnostic> {
        for msg in self.buffered.drain(..) {
            if let Some(result) = as_publish_diagnostics(&msg) {
                return result.diagnostics;
            }
        }

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.receive(remaining) {
                Some(msg) => {
                    if let Some(result) = as_publish_diagnostics(&msg) {
                        return result.diagnostics;
                    }
                }
                None => return Vec::new(),
            }
        }
    }

    pub fn await_diagnostics_for(&mut self, uri: &str) -> Option<Vec<Diagnostic>> {
        self.await_versioned_diagnostics_for(uri)
            .map(|diagnostics| diagnostics.diagnostics)
    }

    pub fn await_versioned_diagnostics_for(
        &mut self,
        uri: &str,
    ) -> Option<PublishDiagnosticsParams> {
        self.await_diagnostics_matching(uri, |_| true)
    }

    pub fn await_diagnostics_matching(
        &mut self,
        uri: &str,
        predicate: impl Fn(&[Diagnostic]) -> bool,
    ) -> Option<PublishDiagnosticsParams> {
        let matches = |msg: &Value| {
            as_publish_diagnostics(msg).is_some_and(|result| result.uri.as_str() == uri)
        };

        while let Some(pos) = self.buffered.iter().position(matches) {
            let msg = self.buffered.remove(pos);
            if let Some(result) = as_publish_diagnostics(&msg)
                && predicate(&result.diagnostics)
            {
                return Some(result);
            }
        }

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let msg = self.receive(remaining)?;
            let Some(result) = as_publish_diagnostics(&msg) else {
                continue;
            };
            if result.uri.as_str() != uri {
                self.buffered.push(msg);
                continue;
            }
            if predicate(&result.diagnostics) {
                return Some(result);
            }
        }
    }

    pub fn open(&mut self, uri: &str, content: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {"uri": uri, "languageId": "lisette", "version": 1, "text": content}
            }),
        );
    }

    pub fn change(&mut self, uri: &str, content: &str, version: i32) {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": uri, "version": version},
                "contentChanges": [{"text": content}]
            }),
        );
    }

    pub fn save(&mut self, uri: &str) {
        self.notify(
            "textDocument/didSave",
            json!({"textDocument": {"uri": uri}}),
        );
    }

    pub fn change_watched_files(&mut self, changes: &[(Url, FileChangeType)]) {
        let changes: Vec<_> = changes
            .iter()
            .map(|(uri, kind)| json!({"uri": uri, "type": kind}))
            .collect();
        self.notify(
            "workspace/didChangeWatchedFiles",
            json!({"changes": changes}),
        );
    }

    pub fn change_configuration(&mut self) {
        self.notify("workspace/didChangeConfiguration", json!({"settings": {}}));
    }

    pub fn close(&mut self, uri: &str) {
        self.notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        );
    }

    pub fn hover(&mut self, uri: &str, line: u32, character: u32) -> Option<Hover> {
        self.request(
            "textDocument/hover",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character}
            }),
        )
    }

    pub fn goto_definition(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
    ) -> Option<GotoDefinitionResponse> {
        self.request(
            "textDocument/definition",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character}
            }),
        )
    }

    pub fn references(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
        include_declaration: bool,
    ) -> Option<Vec<Location>> {
        self.request(
            "textDocument/references",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character},
                "context": {"includeDeclaration": include_declaration}
            }),
        )
    }

    pub fn completion(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
    ) -> Option<CompletionResponse> {
        self.request(
            "textDocument/completion",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character}
            }),
        )
    }

    pub fn signature_help(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
    ) -> Option<SignatureHelp> {
        self.request(
            "textDocument/signatureHelp",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character}
            }),
        )
    }

    pub fn inlay_hint(
        &mut self,
        uri: &str,
        start: (u32, u32),
        end: (u32, u32),
    ) -> Option<Vec<InlayHint>> {
        self.request(
            "textDocument/inlayHint",
            json!({
                "textDocument": {"uri": uri},
                "range": {
                    "start": {"line": start.0, "character": start.1},
                    "end": {"line": end.0, "character": end.1}
                }
            }),
        )
    }

    pub fn try_prepare_rename(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
    ) -> Result<Option<PrepareRenameResponse>, String> {
        self.try_request(
            "textDocument/prepareRename",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character}
            }),
        )
    }

    pub fn prepare_rename(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
    ) -> Option<PrepareRenameResponse> {
        self.try_prepare_rename(uri, line, character)
            .expect("prepareRename request failed")
    }

    pub fn try_rename(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<Option<WorkspaceEdit>, String> {
        self.try_request(
            "textDocument/rename",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character},
                "newName": new_name
            }),
        )
    }

    pub fn rename(
        &mut self,
        uri: &str,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Option<WorkspaceEdit> {
        self.try_rename(uri, line, character, new_name)
            .expect("rename request failed")
    }

    pub fn code_action(
        &mut self,
        uri: &str,
        start: (u32, u32),
        end: (u32, u32),
    ) -> Option<CodeActionResponse> {
        self.request(
            "textDocument/codeAction",
            json!({
                "textDocument": {"uri": uri},
                "range": {
                    "start": {"line": start.0, "character": start.1},
                    "end": {"line": end.0, "character": end.1}
                },
                "context": {"diagnostics": []}
            }),
        )
    }

    pub fn formatting(&mut self, uri: &str) -> Option<Vec<TextEdit>> {
        self.request(
            "textDocument/formatting",
            json!({
                "textDocument": {"uri": uri},
                "options": {"tabSize": 4, "insertSpaces": true}
            }),
        )
    }

    pub fn document_symbol(&mut self, uri: &str) -> Option<DocumentSymbolResponse> {
        self.request(
            "textDocument/documentSymbol",
            json!({"textDocument": {"uri": uri}}),
        )
    }

    pub fn shutdown(&mut self) {
        let _: Value = self.request("shutdown", json!(null));
    }

    pub fn exit(&mut self) {
        self.notify("exit", json!(null));
    }

    pub fn await_exit_code(self) -> i32 {
        let Transport::Threaded { exit_code, .. } = self.transport else {
            panic!("only a threaded client has a server exit code");
        };
        exit_code.join().expect("server thread panicked")
    }
}

fn as_publish_diagnostics(msg: &Value) -> Option<PublishDiagnosticsParams> {
    if msg.get("method") != Some(&json!("textDocument/publishDiagnostics")) {
        return None;
    }
    serde_json::from_value(msg.get("params")?.clone()).ok()
}

pub fn hover_content(hover: &Hover) -> String {
    match &hover.contents {
        HoverContents::Markup(m) => m.value.clone(),
        HoverContents::Scalar(MarkedString::String(s)) => s.clone(),
        HoverContents::Scalar(MarkedString::LanguageString(ls)) => ls.value.clone(),
        HoverContents::Array(arr) => arr
            .first()
            .map(|ms| match ms {
                MarkedString::String(s) => s.clone(),
                MarkedString::LanguageString(ls) => ls.value.clone(),
            })
            .unwrap_or_default(),
    }
}

pub fn definition_location(response: &GotoDefinitionResponse) -> Option<Location> {
    match response {
        GotoDefinitionResponse::Scalar(loc) => Some(loc.clone()),
        GotoDefinitionResponse::Array(arr) => arr.first().cloned(),
        GotoDefinitionResponse::Link(links) => links.first().map(|l| Location {
            uri: l.target_uri.clone(),
            range: l.target_selection_range,
        }),
    }
}

/// Reads the file a definition `Location` points to and returns the text from
/// the range start to end of line, so a test can assert the jump landed on the
/// expected symbol rather than merely on some file.
pub fn definition_target_text(location: &Location) -> String {
    let path = location
        .uri
        .to_file_path()
        .expect("location uri should be a file path");
    let source = fs::read_to_string(&path).expect("definition file should be readable");
    let line = source
        .lines()
        .nth(location.range.start.line as usize)
        .expect("range line should exist");
    line[location.range.start.character as usize..].to_string()
}

pub fn completion_items(response: &CompletionResponse) -> &[CompletionItem] {
    match response {
        CompletionResponse::Array(items) => items,
        CompletionResponse::List(list) => &list.items,
    }
}

pub fn completion_labels(response: &CompletionResponse) -> Vec<String> {
    match response {
        CompletionResponse::Array(items) => items.iter().map(|i| i.label.clone()).collect(),
        CompletionResponse::List(list) => list.items.iter().map(|i| i.label.clone()).collect(),
    }
}

pub fn offset_of(text: &str, position: Position) -> usize {
    let line_start: usize = text
        .split_inclusive('\n')
        .take(position.line as usize)
        .map(str::len)
        .sum();
    let mut units = 0;
    let line = text.get(line_start..).unwrap_or_default();
    let within: usize = line
        .chars()
        .take_while(|c| {
            units += c.len_utf16() as u32;
            units <= position.character
        })
        .map(char::len_utf8)
        .sum();
    line_start + within
}

pub fn apply_edits(text: &str, edits: &[TextEdit]) -> String {
    let mut ordered: Vec<&TextEdit> = edits.iter().collect();
    ordered.sort_by_key(|edit| (edit.range.start.line, edit.range.start.character));
    let mut result = text.to_string();
    for edit in ordered.into_iter().rev() {
        let start = offset_of(text, edit.range.start);
        let end = offset_of(text, edit.range.end);
        result.replace_range(start..end, &edit.new_text);
    }
    result
}

pub fn doc_end(content: &str) -> (u32, u32) {
    let line = content.matches('\n').count() as u32;
    let last_line = content.rsplit('\n').next().unwrap_or("");
    let character = last_line.chars().map(|c| c.len_utf16() as u32).sum();
    (line, character)
}

/// Strips the single `~` cursor marker from a fixture and returns the clean
/// source plus the marker's LSP position.
pub fn cursor(source: &str) -> (String, u32, u32) {
    let (clean, positions) = cursors(source);
    let [(line, character)] = positions[..] else {
        panic!(
            "fixture should contain exactly one ~ marker, found {}",
            positions.len()
        );
    };
    (clean, line, character)
}

/// Strips every `~` cursor marker from a fixture and returns the clean source
/// plus each marker's LSP position (line, UTF-16 character), in source order.
pub fn cursors(source: &str) -> (String, Vec<(u32, u32)>) {
    let mut clean = String::with_capacity(source.len());
    let mut positions = Vec::new();
    let mut line = 0u32;
    let mut character = 0u32;
    for c in source.chars() {
        match c {
            '~' => positions.push((line, character)),
            '\n' => {
                line += 1;
                character = 0;
                clean.push(c);
            }
            _ => {
                character += c.len_utf16() as u32;
                clean.push(c);
            }
        }
    }
    assert!(!positions.is_empty(), "fixture should contain a ~ marker");
    (clean, positions)
}

pub fn inlay_hint_triples(hints: &[InlayHint]) -> Vec<(u32, u32, String)> {
    hints
        .iter()
        .map(|h| {
            let label = match &h.label {
                InlayHintLabel::String(s) => s.clone(),
                InlayHintLabel::LabelParts(parts) => {
                    parts.iter().map(|p| p.value.clone()).collect()
                }
            };
            (h.position.line, h.position.character, label)
        })
        .collect()
}

pub fn symbol_names(response: &DocumentSymbolResponse) -> Vec<String> {
    match response {
        DocumentSymbolResponse::Flat(s) => s.iter().map(|s| s.name.clone()).collect(),
        DocumentSymbolResponse::Nested(s) => s.iter().map(|s| s.name.clone()).collect(),
    }
}

pub struct BuildGate {
    pub builds: AtomicUsize,
    entered: mpsc::Sender<()>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl BuildGate {
    pub fn new() -> (Arc<Self>, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered, waiting) = mpsc::channel();
        let (release, released) = mpsc::channel();
        (
            Arc::new(Self {
                builds: AtomicUsize::new(0),
                entered,
                release: Mutex::new(released),
            }),
            waiting,
            release,
        )
    }
}

#[derive(Debug)]
struct UnusedBindgen;

impl deps::Bindgen for UnusedBindgen {
    fn run(&self, _: &deps::GoPackage) -> Result<(), deps::BindgenFailure> {
        panic!("these fixtures have no third-party Go imports")
    }
}

impl deps::BindgenSetup for BuildGate {
    fn for_project(&self, _: &Path, _: deps::Target) -> Result<deps::BindgenSession, String> {
        if self.builds.fetch_add(1, Ordering::SeqCst) == 0 {
            self.entered.send(()).unwrap();
            self.release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
        }
        Ok(deps::BindgenSession::new(
            Arc::new(UnusedBindgen),
            Box::new(tempfile::tempfile().unwrap()),
        ))
    }

    fn for_script(
        &self,
        _: &str,
        _: &Path,
    ) -> Result<(deps::TypedefLocator, Option<deps::ScriptSession>), String> {
        Ok((deps::TypedefLocator::default(), None))
    }
}

pub struct InstallGate {
    builds: AtomicUsize,
    entered: mpsc::Sender<()>,
    release: Arc<Mutex<mpsc::Receiver<()>>>,
}

impl InstallGate {
    pub fn new() -> (Arc<Self>, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered, waiting) = mpsc::channel();
        let (release, released) = mpsc::channel();
        (
            Arc::new(Self {
                builds: AtomicUsize::new(0),
                entered,
                release: Arc::new(Mutex::new(released)),
            }),
            waiting,
            release,
        )
    }
}

#[derive(Debug)]
struct HeldBindgen {
    entered: mpsc::Sender<()>,
    release: Arc<Mutex<mpsc::Receiver<()>>>,
}

impl deps::Bindgen for HeldBindgen {
    fn run(&self, _: &deps::GoPackage) -> Result<(), deps::BindgenFailure> {
        panic!("these fixtures have no third-party Go imports")
    }
}

impl Drop for HeldBindgen {
    fn drop(&mut self) {
        self.entered.send(()).unwrap();
        self.release
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
    }
}

impl deps::BindgenSetup for InstallGate {
    fn for_project(&self, _: &Path, _: deps::Target) -> Result<deps::BindgenSession, String> {
        let bindgen: Arc<dyn deps::Bindgen> = if self.builds.fetch_add(1, Ordering::SeqCst) == 0 {
            Arc::new(HeldBindgen {
                entered: self.entered.clone(),
                release: Arc::clone(&self.release),
            })
        } else {
            Arc::new(UnusedBindgen)
        };
        Ok(deps::BindgenSession::new(
            bindgen,
            Box::new(tempfile::tempfile().unwrap()),
        ))
    }

    fn for_script(
        &self,
        _: &str,
        _: &Path,
    ) -> Result<(deps::TypedefLocator, Option<deps::ScriptSession>), String> {
        Ok((deps::TypedefLocator::default(), None))
    }
}

#[derive(Default)]
pub struct BuildCounter(pub AtomicUsize);

impl deps::BindgenSetup for BuildCounter {
    fn for_project(&self, _: &Path, _: deps::Target) -> Result<deps::BindgenSession, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(deps::BindgenSession::new(
            Arc::new(UnusedBindgen),
            Box::new(tempfile::tempfile().unwrap()),
        ))
    }

    fn for_script(
        &self,
        _: &str,
        _: &Path,
    ) -> Result<(deps::TypedefLocator, Option<deps::ScriptSession>), String> {
        Ok((deps::TypedefLocator::default(), None))
    }
}

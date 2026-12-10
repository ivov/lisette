mod method;
pub(crate) mod position;
mod types;
mod uri;

use std::borrow::Cow;
use std::io::{self, BufRead, Write};
use std::sync::mpsc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(crate) use method::Method;
pub use types::*;

pub(crate) type RpcResult<T> = Result<T, Error>;

#[derive(Clone, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub(crate) enum RequestId {
    Number(i64),
    String(String),
}

const FILE_WATCH_REGISTRATION_ID: &str = "lisette/file-watchers";

#[derive(Debug)]
pub(crate) struct Error {
    pub(crate) code: i32,
    pub(crate) message: Cow<'static, str>,
    pub(crate) data: Option<Value>,
}

impl Error {
    const INVALID_PARAMS: i32 = -32602;

    pub(crate) fn request_failed(message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            code: -32803,
            message: message.into(),
            data: None,
        }
    }

    pub(crate) fn cancelled() -> Self {
        Self {
            code: -32800,
            message: "Request cancelled".into(),
            data: None,
        }
    }

    pub(crate) fn content_modified() -> Self {
        Self {
            code: -32801,
            message: "Content changed during the request".into(),
            data: None,
        }
    }

    pub(crate) fn internal(message: &'static str) -> Self {
        Self {
            code: -32603,
            message: message.into(),
            data: None,
        }
    }

    pub(crate) fn invalid_params(message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            code: Self::INVALID_PARAMS,
            message: message.into(),
            data: None,
        }
    }

    pub(crate) fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: Cow::Owned(format!("Method not found: {method}")),
            data: None,
        }
    }

    pub(crate) fn invalid_request(message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            code: -32600,
            message: message.into(),
            data: None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Client {
    sender: mpsc::Sender<Value>,
}

impl Client {
    pub(crate) fn new(sender: mpsc::Sender<Value>) -> Self {
        Self { sender }
    }

    pub(crate) fn respond(&self, id: RequestId, response: RpcResult<Value>) {
        self.reply(json!(id), response);
    }

    pub(crate) fn reply(&self, id: Value, response: RpcResult<Value>) {
        match response {
            Ok(result) => {
                let _ = self
                    .sender
                    .send(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
            }
            Err(error) => send_error(&self.sender, id, error),
        }
    }

    pub(crate) fn register_file_watchers(&self) {
        let _ = self.sender.send(json!({
            "jsonrpc": "2.0",
            "id": FILE_WATCH_REGISTRATION_ID,
            "method": "client/registerCapability",
            "params": { "registrations": [{
                "id": FILE_WATCH_REGISTRATION_ID,
                "method": "workspace/didChangeWatchedFiles",
                "registerOptions": { "watchers": [
                    { "globPattern": "**/*.lis", "kind": 7 },
                    { "globPattern": "**/lisette.toml", "kind": 7 }
                ] }
            }] }
        }));
    }

    pub(crate) fn handle_response(&self, message: &Value) {
        if message.get("id").and_then(Value::as_str) == Some(FILE_WATCH_REGISTRATION_ID)
            && let Some(error) = message.get("error")
        {
            self.log_message(
                MessageType::WARNING,
                format!("Could not register file watchers: {error}"),
            );
        }
    }

    pub(crate) fn publish_diagnostics(
        &self,
        uri: Url,
        diagnostics: Vec<Diagnostic>,
        version: Option<i32>,
    ) {
        self.notify(
            "textDocument/publishDiagnostics",
            PublishDiagnosticsParams {
                uri,
                diagnostics,
                version,
            },
        );
    }

    pub(crate) fn log_message(&self, kind: MessageType, message: impl Into<String>) {
        #[derive(Serialize)]
        struct Params {
            #[serde(rename = "type")]
            kind: MessageType,
            message: String,
        }

        self.notify(
            "window/logMessage",
            Params {
                kind,
                message: message.into(),
            },
        );
    }

    fn notify(&self, method: &'static str, params: impl Serialize) {
        let Ok(params) = serde_json::to_value(params) else {
            return;
        };
        let _ = self.sender.send(json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }));
    }
}

pub(crate) fn send_error(sender: &mpsc::Sender<Value>, id: Value, error: Error) {
    let body = match error.data {
        Some(data) => json!({
            "code": error.code,
            "message": error.message,
            "data": data,
        }),
        None => json!({
            "code": error.code,
            "message": error.message,
        }),
    };
    let _ = sender.send(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": body,
    }));
}

#[doc(hidden)]
pub fn read_message(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut content_length = None;
    let mut line = String::new();

    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let header = line.trim_end_matches(['\r', '\n']);
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("Content-Length")
        {
            content_length = value.trim().parse::<usize>().ok();
        }
    }

    let length = content_length
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length"))?;
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(io::Error::other)
}

#[doc(hidden)]
pub fn write_message(writer: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message).map_err(io::Error::other)?;
    writer.write_all(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes())?;
    writer.write_all(&body)?;
    writer.flush()
}

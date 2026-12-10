#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Method {
    Initialize,
    Initialized,
    Shutdown,
    Exit,
    CancelRequest,
    DidOpen,
    DidChange,
    DidSave,
    DidClose,
    DidChangeWatchedFiles,
    DidChangeConfiguration,
    Formatting,
    Hover,
    InlayHint,
    Definition,
    DocumentSymbol,
    References,
    PrepareRename,
    Rename,
    CodeAction,
    Completion,
    SignatureHelp,
}

impl Method {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        let method = match name {
            "initialize" => Self::Initialize,
            "initialized" => Self::Initialized,
            "shutdown" => Self::Shutdown,
            "exit" => Self::Exit,
            "$/cancelRequest" => Self::CancelRequest,
            "textDocument/didOpen" => Self::DidOpen,
            "textDocument/didChange" => Self::DidChange,
            "textDocument/didSave" => Self::DidSave,
            "textDocument/didClose" => Self::DidClose,
            "workspace/didChangeWatchedFiles" => Self::DidChangeWatchedFiles,
            "workspace/didChangeConfiguration" => Self::DidChangeConfiguration,
            "textDocument/formatting" => Self::Formatting,
            "textDocument/hover" => Self::Hover,
            "textDocument/inlayHint" => Self::InlayHint,
            "textDocument/definition" => Self::Definition,
            "textDocument/documentSymbol" => Self::DocumentSymbol,
            "textDocument/references" => Self::References,
            "textDocument/prepareRename" => Self::PrepareRename,
            "textDocument/rename" => Self::Rename,
            "textDocument/codeAction" => Self::CodeAction,
            "textDocument/completion" => Self::Completion,
            "textDocument/signatureHelp" => Self::SignatureHelp,
            _ => return None,
        };
        Some(method)
    }

    pub(crate) fn is_semantic(self) -> bool {
        match self {
            Self::Formatting
            | Self::Hover
            | Self::InlayHint
            | Self::Definition
            | Self::DocumentSymbol
            | Self::References
            | Self::PrepareRename
            | Self::Rename
            | Self::CodeAction
            | Self::Completion
            | Self::SignatureHelp => true,
            Self::Initialize
            | Self::Initialized
            | Self::Shutdown
            | Self::Exit
            | Self::CancelRequest
            | Self::DidOpen
            | Self::DidChange
            | Self::DidSave
            | Self::DidClose
            | Self::DidChangeWatchedFiles
            | Self::DidChangeConfiguration => false,
        }
    }
}

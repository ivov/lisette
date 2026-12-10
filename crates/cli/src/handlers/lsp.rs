use std::sync::Arc;

use deps::BindgenSetup;

use crate::workspace::WorkspaceBindgenSetup;
use std::io;

pub fn lsp() -> i32 {
    let setup: Arc<dyn BindgenSetup> = Arc::new(WorkspaceBindgenSetup);
    lsp::serve(io::stdin().lock(), io::stdout(), Some(setup))
}

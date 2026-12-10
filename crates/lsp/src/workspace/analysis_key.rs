use std::path::PathBuf;

use crate::protocol::Url;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum AnalysisKey {
    Package {
        project_root: PathBuf,
        external_test: bool,
        package_id: String,
    },
    Document {
        uri: Url,
    },
}

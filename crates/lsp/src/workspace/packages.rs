use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use deps::{ImportablePackage, TypedefLocator};
use syntax::package_id::go_import_default_name;

use crate::runtime::clock::Instant;
use std::path::Path;

const REFRESH_AFTER: Duration = Duration::from_secs(2);

pub(crate) struct Importable {
    pub(crate) name: String,
    pub(crate) package: ImportablePackage,
}

pub(crate) struct PackageIndex {
    discovered: Mutex<Option<Discovered>>,
    refresh_after: Duration,
}

impl Default for PackageIndex {
    fn default() -> Self {
        Self {
            discovered: Mutex::default(),
            refresh_after: REFRESH_AFTER,
        }
    }
}

struct Discovered {
    root: Option<PathBuf>,
    stamp: String,
    walked: Instant,
    packages: Arc<Vec<Importable>>,
}

pub(crate) struct PackageResolver {
    locator: TypedefLocator,
    index: Arc<PackageIndex>,
}

impl PackageResolver {
    pub(crate) fn new(locator: TypedefLocator, index: Arc<PackageIndex>) -> Self {
        Self { locator, index }
    }

    pub(crate) fn packages(&self) -> Arc<Vec<Importable>> {
        let root = self.locator.project_root();
        let stamp = self.locator.declared_stamp();

        let mut discovered = self
            .index
            .discovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);

        if let Some(current) = discovered.as_ref()
            && current.root.as_deref() == root
            && current.stamp == stamp
            && current.walked.elapsed() < self.index.refresh_after
        {
            return Arc::clone(&current.packages);
        }

        let locator = root
            .and_then(|root| TypedefLocator::from_project(root).ok())
            .unwrap_or_else(|| self.locator.with_fresh_local_stamp());

        let packages: Arc<Vec<Importable>> = Arc::new(
            locator
                .importable_packages()
                .into_iter()
                .map(|package| {
                    let name = package
                        .declared_package_name()
                        .unwrap_or_else(|| go_import_default_name(&package.path).to_string());
                    Importable { name, package }
                })
                .collect(),
        );

        *discovered = Some(Discovered {
            root: root.map(Path::to_path_buf),
            stamp,
            walked: Instant::now(),
            packages: Arc::clone(&packages),
        });

        packages
    }
}

use crate::driver::{PARALLEL_THRESHOLD, ScannedFile};
use crate::input::loader as semantics_loader;
use crate::input::loader::Loader;
use crate::model::store::Store;
use diagnostics::LocalSink;
use rustc_hash::FxHashMap;
use syntax::imports::scan_imports;
use syntax::program::PackageId;

struct ScanJob {
    package_id: PackageId,
    file_id: u32,
    filename: String,
    display_path: String,
    source: String,
}

/// Reads and scans every file of the given packages. The parse waits for the cache.
pub(super) fn batch_scan_packages(
    packages: &[PackageId],
    store: &mut Store,
    loader: Option<&dyn Loader>,
    sink: &LocalSink,
    include_tests: bool,
    has_project_root: bool,
) -> FxHashMap<PackageId, Vec<ScannedFile>> {
    let Some(fs) = loader else {
        return FxHashMap::default();
    };

    let to_read: Vec<&PackageId> = packages.iter().filter(|m| !store.has(m)).collect();
    let folders: Vec<(&PackageId, Vec<(String, semantics_loader::FileContent)>)> =
        if to_read.len() < PARALLEL_THRESHOLD {
            to_read
                .into_iter()
                .map(|m| (m, read_folder(fs, m)))
                .collect()
        } else {
            use rayon::prelude::*;
            to_read
                .into_par_iter()
                .map(|m| (m, read_folder(fs, m)))
                .collect()
        };

    let mut jobs: Vec<ScanJob> = Vec::new();
    for (package_id, entries) in folders {
        let is_external_test =
            has_project_root && semantics_loader::is_external_test_package(package_id);
        for (filename, content) in entries {
            if is_external_test {
                match semantics_loader::external_test_file_issue(&filename) {
                    Some(semantics_loader::ExternalTestFileIssue::WrongSuffix) => {
                        sink.push(diagnostics::package_graph::wrong_test_file_suffix(
                            &content.display_path,
                        ));
                        continue;
                    }
                    Some(semantics_loader::ExternalTestFileIssue::NotATestFile) => {
                        sink.push(diagnostics::package_graph::non_test_file_under_tests(
                            &content.display_path,
                        ));
                        continue;
                    }
                    None => {}
                }
                if !include_tests {
                    continue;
                }
            } else {
                match semantics_loader::package_file_action(&filename, include_tests) {
                    semantics_loader::PackageFileAction::Load => {}
                    semantics_loader::PackageFileAction::Skip => continue,
                    semantics_loader::PackageFileAction::Reject(rejection) => {
                        sink.push(rejection.diagnostic(&content.display_path));
                        continue;
                    }
                }
            }
            let file_id = store.new_file_id();
            jobs.push(ScanJob {
                package_id: package_id.clone(),
                file_id,
                filename,
                display_path: content.display_path,
                source: content.source,
            });
        }
    }

    let scanned: Vec<(PackageId, ScannedFile)> = if jobs.len() < PARALLEL_THRESHOLD {
        jobs.into_iter().map(scan_one).collect()
    } else {
        use rayon::prelude::*;
        jobs.into_par_iter().map(scan_one).collect()
    };

    let mut grouped: FxHashMap<PackageId, Vec<ScannedFile>> = FxHashMap::default();
    for (package_id, file) in scanned {
        grouped.entry(package_id).or_default().push(file);
    }
    grouped
}

fn read_folder(fs: &dyn Loader, package_id: &str) -> Vec<(String, semantics_loader::FileContent)> {
    let mut entries: Vec<(String, semantics_loader::FileContent)> =
        fs.scan_folder(package_id).into_iter().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

fn scan_one(job: ScanJob) -> (PackageId, ScannedFile) {
    let file = ScannedFile {
        imports: scan_imports(&job.source, job.file_id),
        file_id: job.file_id,
        name: job.filename,
        display_path: job.display_path,
        source: job.source,
    };
    (job.package_id, file)
}

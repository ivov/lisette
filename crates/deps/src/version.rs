use crate::module_path;

pub fn placeholder_require_version(module_path: &str) -> String {
    match path_major(module_path) {
        Some(major) => format!("v{}.0.0", major),
        None => "v0.0.0".to_string(),
    }
}

pub fn check_version_matches_path(module_path: &str, version: &str) -> Result<(), String> {
    let Some((_, path_major)) = module_path::split_path_version(module_path) else {
        return Ok(());
    };

    let path_major = path_major.strip_suffix("-unstable").unwrap_or(path_major);

    if version.starts_with("v0.0.0-") && path_major == ".v1" {
        return Ok(());
    }

    let Some(actual) = version_major(version) else {
        return Ok(());
    };

    let expected = match path_major.strip_prefix(['/', '.']) {
        Some(required) => required,
        None => {
            if actual <= 1 || build_metadata(version) == Some("incompatible") {
                return Ok(());
            }
            return Err(format!(
                "version `{}` is not valid for module path `{}` (expected v0.x or v1.x)",
                version, module_path
            ));
        }
    };

    if expected.strip_prefix('v').and_then(parse_major_digits) == Some(actual) {
        return Ok(());
    }
    Err(format!(
        "version `{}` is not valid for module path `{}` (expected {}.x)",
        version, module_path, expected
    ))
}

fn build_metadata(version: &str) -> Option<&str> {
    version.split_once('+').map(|(_, build)| build)
}

fn version_major(version: &str) -> Option<u64> {
    version
        .strip_prefix('v')?
        .split(['.', '-', '+'])
        .next()?
        .parse()
        .ok()
}

fn path_major(module_path: &str) -> Option<u64> {
    let (_, path_major) = module_path::split_path_version(module_path)?;
    let digits = path_major
        .strip_suffix("-unstable")
        .unwrap_or(path_major)
        .strip_prefix(['/', '.'])?
        .strip_prefix('v')?;
    parse_major_digits(digits)
}

fn parse_major_digits(digits: &str) -> Option<u64> {
    let is_canonical = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits.len() == 1 || !digits.starts_with('0'));
    is_canonical.then(|| digits.parse().ok()).flatten()
}

pub fn is_exact_version(version: &str) -> bool {
    let Some(rest) = version.strip_prefix('v') else {
        return false;
    };

    let (rest, build) = match rest.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (rest, None),
    };

    let (core, pre_release) = match rest.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (rest, None),
    };

    let mut numbers = core.split('.');
    let (Some(major), Some(minor), Some(patch), None) = (
        numbers.next(),
        numbers.next(),
        numbers.next(),
        numbers.next(),
    ) else {
        return false;
    };

    if ![major, minor, patch].iter().all(|part| is_numeric_id(part)) {
        return false;
    }

    pre_release.is_none_or(|section| section.split('.').all(is_pre_release_id))
        && build.is_none_or(|section| section.split('.').all(is_semver_id))
}

fn is_numeric_id(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().all(|b| b.is_ascii_digit())
        && (part == "0" || !part.starts_with('0'))
}

fn is_pre_release_id(part: &str) -> bool {
    if part.bytes().all(|b| b.is_ascii_digit()) {
        return is_numeric_id(part);
    }
    is_semver_id(part)
}

fn is_semver_id(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

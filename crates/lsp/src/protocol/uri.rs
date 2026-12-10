use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Url(String);

impl<'de> Deserialize<'de> for Url {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|value| Self(normalize(value)))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidUri;

impl fmt::Display for InvalidUri {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid URI or file path")
    }
}

impl Url {
    pub fn parse(value: &str) -> Result<Self, InvalidUri> {
        let Some((scheme, _)) = value.split_once(':') else {
            return Err(InvalidUri);
        };
        if scheme.is_empty()
            || !scheme.bytes().enumerate().all(|(index, byte)| {
                byte.is_ascii_alphabetic()
                    || (index > 0 && (byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.')))
            })
        {
            return Err(InvalidUri);
        }
        Ok(Self(normalize(value.to_string())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn path(&self) -> &str {
        let rest = self
            .0
            .split_once(':')
            .map_or(self.0.as_str(), |(_, rest)| rest);
        if let Some(authority_and_path) = rest.strip_prefix("//") {
            authority_and_path
                .find('/')
                .and_then(|index| authority_and_path.get(index..))
                .unwrap_or("/")
        } else {
            rest
        }
    }

    pub fn from_file_path(path: impl AsRef<Path>) -> Result<Self, InvalidUri> {
        let path = path.as_ref();
        let absolute = path.is_absolute() || (cfg!(target_arch = "wasm32") && path.has_root());
        if !absolute {
            return Err(InvalidUri);
        }

        #[cfg(windows)]
        let raw = {
            use std::path::{Component, Prefix};

            let rendered = path.to_string_lossy().replace('\\', "/");
            if matches!(
                path.components().next(),
                Some(Component::Prefix(prefix))
                    if matches!(prefix.kind(), Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _))
            ) {
                format!("file:{}", percent_encode_path(&rendered))
            } else {
                format!(
                    "file:///{}",
                    percent_encode_path(rendered.trim_start_matches('/'))
                )
            }
        };

        #[cfg(not(windows))]
        let raw = format!("file://{}", percent_encode_path(&path.to_string_lossy()));

        Ok(Self(normalize(raw)))
    }

    pub fn to_file_path(&self) -> Result<PathBuf, InvalidUri> {
        let Some(rest) = self.0.strip_prefix("file:") else {
            return Err(InvalidUri);
        };
        let decoded = percent_decode(rest).ok_or(InvalidUri)?;

        #[cfg(windows)]
        {
            let path = if let Some(path) = decoded.strip_prefix("///") {
                path.replace('/', "\\")
            } else if let Some(unc) = decoded.strip_prefix("//") {
                format!("\\\\{}", unc.replace('/', "\\"))
            } else {
                return Err(InvalidUri);
            };
            Ok(PathBuf::from(path))
        }

        #[cfg(not(windows))]
        {
            let path = decoded.strip_prefix("//").ok_or(InvalidUri)?;
            if !path.starts_with('/') {
                return Err(InvalidUri);
            }
            Ok(PathBuf::from(path))
        }
    }
}

impl fmt::Display for Url {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for Url {
    type Err = InvalidUri;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

fn normalize(uri: String) -> String {
    let Some(decoded) = uri.strip_prefix("file:").and_then(percent_decode) else {
        return uri;
    };
    let normal = format!("file:{}", percent_encode_path(&decoded));

    #[cfg(windows)]
    let normal = {
        let mut normal = normal;
        if let Some(path) = normal.strip_prefix("file:///")
            && path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && path.as_bytes().get(1) == Some(&b':')
        {
            normal["file:///".len()..][..1].make_ascii_uppercase();
        }
        normal
    };

    normal
}

fn percent_encode_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/' | b':') {
            encoded.push(char::from(byte));
        } else {
            use fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte == b'%' {
            let high = *bytes.get(index + 1)?;
            let low = *bytes.get(index + 2)?;
            decoded.push(hex(high)? * 16 + hex(low)?);
            index += 3;
        } else {
            decoded.push(byte);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

use std::env;

use lisette_lsp::protocol::Url;

#[test]
fn a_file_path_with_spaces_and_unicode_converts_both_ways() {
    let path = env::temp_dir().join("lisette uri ☃.lis");
    let uri = Url::from_file_path(&path).expect("absolute path");

    assert_eq!(uri.to_file_path(), Ok(path));
}

#[test]
fn a_relative_file_path_is_not_a_uri() {
    assert!(Url::from_file_path("src/main.lis").is_err());
}

#[test]
fn a_percent_encoded_drive_colon_is_decoded() {
    let uri: Url = serde_json::from_str(r#""file:///C%3A/src/main.lis""#).unwrap();

    assert_eq!(uri.as_str(), "file:///C:/src/main.lis");
}

#[test]
fn percent_encoding_is_normalized_for_either_hex_case() {
    let uri = Url::parse("file:///src/l%69sette%20uri%e2%98%83%4a%4A.lis").unwrap();

    assert_eq!(uri.as_str(), "file:///src/lisette%20uri%E2%98%83JJ.lis");
}

#[test]
fn a_file_uri_with_an_invalid_escape_has_no_file_path() {
    let uri = Url::parse("file:///src/main%zz.lis").unwrap();

    assert_eq!(uri.as_str(), "file:///src/main%zz.lis");
    assert!(uri.to_file_path().is_err());
}

#[test]
fn a_uri_that_is_not_a_file_keeps_its_text() {
    let uri = Url::parse("untitled:Untitled-1%3A").unwrap();

    assert_eq!(uri.as_str(), "untitled:Untitled-1%3A");
}

#[test]
fn a_scheme_starts_with_a_letter_and_continues_with_letters_digits_and_signs() {
    assert!(Url::parse("vs-code+1.x:path").is_ok());
    for invalid in ["no-colon", ":path", "1abc:path", "-abc:path", "a b:path"] {
        assert!(Url::parse(invalid).is_err(), "{invalid} should not parse");
    }
}

#[cfg(windows)]
#[test]
fn a_client_uri_for_a_windows_drive_equals_the_uri_of_its_path() {
    let client: Url = serde_json::from_str(r#""file:///c%3A/src/main.lis""#).unwrap();
    let built = Url::from_file_path(r"c:\src\main.lis").unwrap();

    assert_eq!(client, built);
    assert_eq!(built.as_str(), "file:///C:/src/main.lis");
}

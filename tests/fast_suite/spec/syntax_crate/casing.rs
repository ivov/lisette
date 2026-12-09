use syntax::casing::to_snake_case;

#[test]
fn to_snake_case_handles_acronyms() {
    assert_eq!(to_snake_case("ID"), "id");
    assert_eq!(to_snake_case("URL"), "url");
    assert_eq!(to_snake_case("HTTP"), "http");

    assert_eq!(to_snake_case("HTMLParser"), "html_parser");
    assert_eq!(to_snake_case("XMLHttpRequest"), "xml_http_request");

    assert_eq!(to_snake_case("UserID"), "user_id");
    assert_eq!(to_snake_case("APIKey"), "api_key");

    assert_eq!(to_snake_case("oddsAndEnds"), "odds_and_ends");
    assert_eq!(to_snake_case("FooBar"), "foo_bar");

    assert_eq!(to_snake_case("user_id"), "user_id");
    assert_eq!(to_snake_case("hello"), "hello");
    assert_eq!(to_snake_case(""), "");
}

use syntax::stringify::type_display_name;
use syntax::types::Symbol;

#[test]
fn a_go_type_takes_the_name_of_an_unaliased_import() {
    assert_eq!(
        type_display_name(&Symbol::from_raw("go:net/http.Request")),
        "http.Request"
    );
    assert_eq!(
        type_display_name(&Symbol::from_raw("go:github.com/jackc/pgx/v5.Conn")),
        "pgx.Conn"
    );
}

#[test]
fn a_package_name_that_is_not_an_identifier_keeps_the_path() {
    assert_eq!(
        type_display_name(&Symbol::from_raw("go:gopkg.in/yaml.v3.Node")),
        "gopkg.in/yaml.v3.Node"
    );
    assert_eq!(
        type_display_name(&Symbol::from_raw("go:github.com/google/go-github.Client")),
        "github.com/google/go-github.Client"
    );
}

use syntax::doc_text::{dedent, split_example, to_markdown};

const BUFFERED: &str = "Creates a `Channel` with room for `capacity` values.\n\nExample:\n  // !callout-right room for `4` values before a send waits\n  let jobs = Channel.buffered<int>(4)";

#[test]
fn markdown_drops_callouts_and_fences_the_example() {
    assert_eq!(
        to_markdown(BUFFERED),
        "Creates a `Channel` with room for `capacity` values.\n\nExample:\n\n```lisette\nlet jobs = Channel.buffered<int>(4)\n```"
    );
}

#[test]
fn markdown_without_example_is_the_prose() {
    assert_eq!(to_markdown("Returns the length."), "Returns the length.");
}

#[test]
fn split_example_keeps_prose_and_example_apart() {
    let (prose, example) = split_example(BUFFERED);
    assert_eq!(
        prose,
        "Creates a `Channel` with room for `capacity` values."
    );
    assert_eq!(
        example,
        Some(
            "  // !callout-right room for `4` values before a send waits\n  let jobs = Channel.buffered<int>(4)"
        )
    );
}

#[test]
fn dedent_removes_the_shared_indent_only() {
    assert_eq!(dedent("  a\n\n    b"), "a\n\n  b");
}

pub(crate) fn is_callout_line(line: &str) -> bool {
    line.trim_start()
        .strip_prefix("//")
        .is_some_and(|body| body.trim_start().starts_with("!callout"))
}

pub fn drop_callout_lines(text: &str) -> String {
    text.lines()
        .filter(|line| !is_callout_line(line))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn split_example(doc: &str) -> (&str, Option<&str>) {
    match doc.find("\nExample:\n") {
        Some(position) => {
            let prose = doc[..position].trim_end();
            let example = doc[position + "\nExample:\n".len()..].trim_end();
            (prose, Some(example))
        }
        None => (doc, None),
    }
}

pub fn dedent(text: &str) -> String {
    let indent = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    text.lines()
        .map(|line| line.get(indent..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn to_markdown(doc: &str) -> String {
    let text = drop_callout_lines(doc);
    let (prose, example) = split_example(&text);
    match example {
        Some(example) => format!(
            "{prose}\n\nExample:\n\n```lisette\n{}\n```",
            dedent(example)
        ),
        None => prose.to_string(),
    }
}

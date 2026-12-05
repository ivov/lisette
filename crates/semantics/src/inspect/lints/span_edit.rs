use syntax::ast::Span;

pub(super) fn span_text(source: &str, span: Span) -> Option<&str> {
    source.get(span.byte_offset as usize..span.end() as usize)
}

pub(super) fn statement_deletion(source: &str, stmt: Span) -> Span {
    line_aware_deletion(source, stmt, b';')
}

pub(super) fn match_arm_deletion(source: &str, arm: Span) -> Span {
    line_aware_deletion(source, arm, b',')
}

fn line_aware_deletion(source: &str, item: Span, separator: u8) -> Span {
    let bytes = source.as_bytes();
    let start = item.byte_offset as usize;
    let end = item.end() as usize;

    let mut after = end;
    while after < bytes.len() && matches!(bytes[after], b' ' | b'\t') {
        after += 1;
    }
    let has_separator = after < bytes.len() && bytes[after] == separator;
    if has_separator {
        after += 1;
    }

    let mut line_tail = after;
    while line_tail < bytes.len() && matches!(bytes[line_tail], b' ' | b'\t') {
        line_tail += 1;
    }
    let trailing_blank = line_tail >= bytes.len() || bytes[line_tail] == b'\n';

    let line_start = source[..start].rfind('\n').map_or(0, |i| i + 1);
    let leading_blank = source[line_start..start]
        .bytes()
        .all(|b| matches!(b, b' ' | b'\t'));

    if leading_blank && trailing_blank {
        let line_end = if line_tail < bytes.len() && bytes[line_tail] == b'\n' {
            line_tail + 1
        } else {
            line_tail
        };
        Span::new(
            item.file_id,
            line_start as u32,
            (line_end - line_start) as u32,
        )
    } else if has_separator {
        Span::new(item.file_id, start as u32, (after - start) as u32)
    } else {
        item
    }
}

pub(super) fn list_item_deletion(source: &str, item: Span) -> Span {
    let bytes = source.as_bytes();
    let start = item.byte_offset as usize;
    let end = item.end() as usize;

    let mut after = end;
    while after < bytes.len() && matches!(bytes[after], b' ' | b'\t' | b'\n') {
        after += 1;
    }
    if after < bytes.len() && bytes[after] == b',' {
        let mut trail = after + 1;
        while trail < bytes.len() && matches!(bytes[trail], b' ' | b'\t') {
            trail += 1;
        }
        return Span::new(item.file_id, start as u32, (trail - start) as u32);
    }

    let mut before = start;
    while before > 0 && matches!(bytes[before - 1], b' ' | b'\t' | b'\n') {
        before -= 1;
    }
    if before > 0 && bytes[before - 1] == b',' {
        let new_start = before - 1;
        return Span::new(item.file_id, new_start as u32, (end - new_start) as u32);
    }

    item
}

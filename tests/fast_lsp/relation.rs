use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::thread;

use rustc_hash::FxHashMap;

use deps::TypedefLocator;
use lisette_lsp::protocol::{GotoDefinitionResponse, Location};
use semantics::{
    AnalysisScope, AnalyzeInput, CompilePhase, EntryFile, MemoryLoader, ProjectKind, RecoverTarget,
    analyze,
};
use syntax::ast::Span;
use syntax::lex::{Lexer, TokenKind};

use crate::_harness::go::{harvest_snapshots, repo_root, snapshots_dir};
use crate::_harness::wrap::wrap;
use crate::lsp_harness::TestClient;

const ENTRY_FILE_ID: u32 = 0;

struct Program {
    name: String,
    source: String,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Target {
    path: String,
    line: u32,
    character: u32,
}

fn as_script(source: &str) -> String {
    if source.lines().any(|line| line.starts_with("fn main()")) {
        return source.to_string();
    }
    format!("{source}\nfn main() {{}}\n")
}

fn corpus_programs() -> Vec<Program> {
    let mut programs: Vec<Program> = harvest_snapshots(&snapshots_dir("emit"))
        .into_iter()
        .map(|test| Program {
            name: format!("emit/{}", test.name),
            source: as_script(&wrap(&test.input)),
        })
        .collect();
    let corpus = repo_root().join("fuzz/seed_corpus");
    let mut paths: Vec<_> = fs::read_dir(&corpus)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    paths.sort();
    for path in paths {
        if let Ok(source) = fs::read_to_string(&path) {
            programs.push(Program {
                name: format!("seed/{}", path.file_name().unwrap().to_string_lossy()),
                source: as_script(&wrap(&source)),
            });
        }
    }
    programs
}

fn lsp_test_programs() -> Vec<Program> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fast_lsp.rs");
    let text = fs::read_to_string(&path).expect("fast_lsp.rs is readable");
    string_literals(&text)
        .into_iter()
        .enumerate()
        .filter(|(_, literal)| literal.contains("fn ") && parses_cleanly(literal))
        .map(|(index, source)| Program {
            name: format!("fast_lsp/{index}"),
            source,
        })
        .collect()
}

fn string_literals(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut literals = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if text[index..].starts_with("//") {
            index += text[index..].find('\n').unwrap_or(text.len() - index);
            continue;
        }
        if text[index..].starts_with("r#\"") {
            let start = index + 3;
            let Some(length) = text[start..].find("\"#") else {
                break;
            };
            literals.push(text[start..start + length].to_string());
            index = start + length + 2;
            continue;
        }
        if bytes[index] == b'\'' && bytes.get(index + 2) == Some(&b'\'') {
            index += 3;
            continue;
        }
        if bytes[index] == b'"' {
            let mut literal = String::new();
            let mut position = index + 1;
            let mut characters = text[position..].chars();
            while let Some(character) = characters.next() {
                position += character.len_utf8();
                match character {
                    '"' => break,
                    '\\' => {
                        let Some(escaped) = characters.next() else {
                            break;
                        };
                        position += escaped.len_utf8();
                        match escaped {
                            'n' => literal.push('\n'),
                            't' => literal.push('\t'),
                            '\n' => {
                                let rest = characters.as_str();
                                let trimmed = rest.trim_start();
                                position += rest.len() - trimmed.len();
                                characters = trimmed.chars();
                            }
                            other => literal.push(other),
                        }
                    }
                    other => literal.push(other),
                }
            }
            literals.push(literal);
            index = position;
            continue;
        }
        index += text[index..].chars().next().map_or(1, char::len_utf8);
    }
    literals
}

fn parses_cleanly(source: &str) -> bool {
    syntax::build_ast(source, ENTRY_FILE_ID).errors.is_empty()
}

fn line_and_character(source: &str, offset: u32) -> (u32, u32) {
    let before = &source[..offset as usize];
    let line = before.matches('\n').count() as u32;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    let character = before[line_start..].encode_utf16().count() as u32;
    (line, character)
}

fn trailing_name(text: &str) -> Option<(u32, u32)> {
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    if text.ends_with(is_name) {
        let start = text
            .rfind(|c: char| !is_name(c))
            .map_or(0, |index| index + 1);
        return Some((start as u32, (text.len() - start) as u32));
    }
    let head = text
        .find(|c: char| !(is_name(c) || c == '.' || c.is_whitespace()))
        .unwrap_or(text.len());
    let head = &text[..head];
    let end = head.trim_end().len();
    let start = head[..end]
        .rfind(|c: char| !is_name(c))
        .map_or(0, |index| index + 1);
    (start < end).then_some((start as u32, (end - start) as u32))
}

struct Record {
    uses: FxHashMap<(u32, u32), Vec<Target>>,
    unnavigable: FxHashMap<(u32, u32), ()>,
}

fn record_of(program: &Program, filename: &str) -> Option<Record> {
    let loader = MemoryLoader::new();
    let locator = TypedefLocator::default();
    let analysis = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Script {
            inside_project: false,
        },
        loader: &loader,
        entry: Some(EntryFile::recovering(
            program.source.clone(),
            filename.to_string(),
            filename.to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: ProjectKind::Binary,
        locator: &locator,
        go_module: "",
        disable_cache: true,
        recover_target: RecoverTarget::None,
    });
    if analysis.failed() {
        return None;
    }
    let files = &analysis.emit_input.files;
    let target_of = |span: Span| -> Option<Target> {
        let file = files.get(&span.file_id)?;
        let path = if span.file_id == ENTRY_FILE_ID {
            format!("/{filename}")
        } else {
            file.source_path.as_ref()?.to_string_lossy().into_owned()
        };
        let (line, character) = line_and_character(&file.source, span.byte_offset);
        Some(Target {
            path,
            line,
            character,
        })
    };
    let mut record = Record {
        uses: FxHashMap::default(),
        unnavigable: FxHashMap::default(),
    };
    for usage in analysis.usages().in_file(ENTRY_FILE_ID) {
        let span = usage.usage_span;
        let text = &program.source
            [span.byte_offset as usize..(span.byte_offset + span.byte_length) as usize];
        let Some((offset, length)) = trailing_name(text) else {
            continue;
        };
        let key = (span.byte_offset + offset, length);
        match target_of(usage.definition_span) {
            Some(target) => record.uses.entry(key).or_default().push(target),
            None => {
                record.unnavigable.insert(key, ());
            }
        }
    }
    Some(record)
}

fn lsp_target(location: &Location) -> Target {
    let path = location
        .uri
        .to_file_path()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    Target {
        path,
        line: location.range.start.line,
        character: location.range.start.character,
    }
}

fn differences(client: &mut TestClient, index: usize, program: &Program) -> Vec<String> {
    let filename = format!("relation{index}.lis");
    let Some(record) = record_of(program, &filename) else {
        return Vec::new();
    };
    let uri = format!("file:///{filename}");
    client.open(&uri, &program.source);
    let lexed = Lexer::new(&program.source, ENTRY_FILE_ID).lex();
    let mut found = Vec::new();
    for token in lexed.tokens {
        if token.kind != TokenKind::Identifier {
            continue;
        }
        let key = (token.byte_offset, token.text.len() as u32);
        if record.unnavigable.contains_key(&key) {
            continue;
        }
        let (line, character) = line_and_character(&program.source, token.byte_offset);
        let answer = client
            .goto_definition(&uri, line, character)
            .and_then(|response| match response {
                GotoDefinitionResponse::Scalar(location) => Some(location),
                GotoDefinitionResponse::Array(mut locations) => locations.pop(),
                GotoDefinitionResponse::Link(_) => None,
            })
            .map(|location| lsp_target(&location));
        let itself = Target {
            path: format!("/{filename}"),
            line,
            character,
        };
        let recorded = record.uses.get(&key);
        let agrees = match (recorded, &answer) {
            (Some(targets), Some(answer)) => targets.contains(answer),
            (Some(_), None) => false,
            (None, None) => true,
            (None, Some(answer)) => *answer == itself,
        };
        if !agrees {
            let source_line = program.source.lines().nth(line as usize).unwrap_or("");
            let target_line = |target: &Target| {
                let text = if target.path == itself.path {
                    program.source.clone()
                } else {
                    fs::read_to_string(&target.path).unwrap_or_default()
                };
                text.lines()
                    .nth(target.line as usize)
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            found.push(format!(
                "{} {}:{} `{}` record={:?} lsp={:?}\n    {}\n    record: {:?}\n    lsp: {:?}",
                program.name,
                line,
                character,
                token.text,
                recorded,
                answer,
                source_line.trim(),
                recorded.map(|targets| targets.iter().map(target_line).collect::<Vec<_>>()),
                answer.as_ref().map(target_line),
            ));
        }
    }
    client.close(&uri);
    found
}

#[test]
fn every_name_resolves_to_the_checker_record() {
    let mut programs = corpus_programs();
    programs.extend(lsp_test_programs());
    let chunk_size = programs.len().div_ceil(8);
    let found: BTreeMap<usize, Vec<String>> = thread::scope(|scope| {
        let workers: Vec<_> = programs
            .chunks(chunk_size)
            .enumerate()
            .map(|(chunk_index, chunk)| {
                scope.spawn(move || {
                    let mut client = TestClient::new();
                    client.initialize();
                    let found: Vec<String> = chunk
                        .iter()
                        .enumerate()
                        .flat_map(|(index, program)| {
                            differences(&mut client, chunk_index * chunk_size + index, program)
                        })
                        .collect();
                    client.shutdown();
                    (chunk_index, found)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a relation worker panicked"))
            .collect()
    });
    let found: Vec<String> = found.into_values().flatten().collect();
    assert!(
        found.is_empty(),
        "{} names resolve differently in the LSP and in the checker record:\n{}",
        found.len(),
        found.join("\n")
    );
}

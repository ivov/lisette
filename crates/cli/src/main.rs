#![expect(clippy::print_stdout, clippy::print_stderr)]

mod agents_md;
mod command;
mod go_cli;
mod handlers;
mod lock;
mod output;
mod panic;
mod reference;
mod shell_words;
mod typedef_regen;
mod typedef_scan;
mod workspace;

use command::Command;
use diagnostics::render::OutputFormat;
use std::env;
use std::path::Path;
use std::process;

fn main() {
    panic::add_handler();

    let mut args = Vec::new();
    for arg in env::args_os() {
        match arg.into_string() {
            Ok(arg) => args.push(arg),
            Err(arg) => {
                cli_error!(
                    "Invalid argument",
                    format!("`{}` is not valid text", arg.to_string_lossy()),
                    "Run `lis help` for usage"
                );
                process::exit(1);
            }
        }
    }

    let command = match Command::parse(args, |path| Path::new(path).is_file()) {
        Ok(command) => command,
        Err(command::ParseError::MissingArgument { command, argument }) => {
            cli_error!(
                "Missing argument",
                format!("`lis {}` requires `{}`", command, argument),
                format!("Run `lis help {}` for usage", command)
            );
            process::exit(1);
        }
        Err(command::ParseError::UnknownCommand(cmd)) => {
            let hint = match Command::suggest(&cmd) {
                Some(suggestion) => format!("Did you mean `{}`?", suggestion),
                None => "Run `lis help` for available commands".to_string(),
            };
            cli_error!(
                "Unknown command",
                format!("`{}` is not a lis command", cmd),
                hint
            );
            process::exit(1);
        }
        Err(command::ParseError::UnknownFlag(flag)) => {
            cli_error!(
                "Unknown flag",
                format!("`{}` is not a valid flag", flag),
                "Run `lis help` for available flags"
            );
            process::exit(1);
        }
        Err(command::ParseError::UnexpectedArgument {
            message,
            reason,
            hint,
        }) => {
            cli_error!(message, reason, hint);
            process::exit(1);
        }
    };

    let ends_with_blank_line = !matches!(
        command,
        Command::Lsp
            | Command::Completions { .. }
            | Command::Check {
                format: OutputFormat::Unix,
                ..
            }
    );
    let exit_code = match command {
        Command::New { name } => handlers::new_project(&name),
        Command::Build {
            path,
            sourcemap,
            go_flags,
            output,
            target,
        } => handlers::build(path, sourcemap, go_flags, output, target),
        Command::Emit {
            path,
            sourcemap,
            output,
            target,
        } => handlers::emit(path, sourcemap, output, target),
        Command::Run {
            target,
            args,
            sourcemap,
            go_flags,
        } => handlers::run(target, args, sourcemap, go_flags),
        Command::Format { path, check } => handlers::format(path, check),
        Command::Check {
            path,
            filter,
            action,
            format,
            target,
        } => handlers::check(path, filter, action, format, target),
        Command::Test {
            path,
            go_flags,
            selection,
        } => handlers::test(path, go_flags, selection),
        Command::Overview => {
            handlers::help::print_main_help();
            0
        }
        Command::Help { command } => {
            match command {
                Some(cmd) => handlers::help::print_command_help(&cmd),
                None => handlers::help::print_help_prompt(),
            }
            0
        }
        Command::Version => {
            handlers::help::print_version();
            0
        }
        Command::Add {
            dependency,
            replace,
            path,
            script,
        } => handlers::add(
            dependency.as_deref(),
            replace.as_deref(),
            path.as_deref(),
            script.as_deref(),
        ),
        Command::Sync { script } => handlers::sync(script.as_deref()),
        Command::Lsp => handlers::lsp(),
        Command::Bindgen { target, verbose } => handlers::bindgen(target, verbose),
        Command::Doc { query } => handlers::doc(query),
        Command::DocSearch { query } => handlers::doc_search(&query),
        Command::Learn => handlers::learn(),
        Command::Completions { shell } => handlers::completions(shell),
        Command::Upgrade => handlers::upgrade(),
    };

    if ends_with_blank_line {
        eprintln!();
    }
    process::exit(exit_code);
}

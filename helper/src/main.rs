//! `convert FILE` prints Markdown, `batch` converts many files for the app window, and `mcp` runs the
//! server for AI apps.

mod access;
mod archive;
mod batch;
mod convert;
mod email;
mod html;
mod office;
mod pdf;
mod search;
mod server;
mod sheets;
mod text;
#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::Path;

fn main() {
    // Messages of libraries about a broken file. The result says it in words that help.
    std::panic::set_hook(Box::new(|_| ()));
    let arguments: Vec<String> = std::env::args_os().skip(1).map(|argument| argument.to_string_lossy().into_owned()).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let code = match arguments[..] {
        ["--version"] => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            0
        }
        ["convert", file] => match convert::convert_file(Path::new(file), &|_| ()) {
            Ok(text) => i32::from(std::io::stdout().write_all(text.as_bytes()).is_err()),
            Err(problem) => {
                eprint!("{}", problem.0);
                2
            }
        },
        ["batch"] => batch::run(std::io::stdout()),
        // AI apps that were connected by 2md 0.1.0 also send "--settings FILE", which is not used any more.
        ["mcp", ..] => server::run(),
        _ => {
            eprintln!("2md-helper convert FILE | batch | mcp | --version");
            2
        }
    };
    std::process::exit(code);
}

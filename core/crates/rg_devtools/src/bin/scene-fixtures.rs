//! Writes the scene fixtures of the Dart painter tests; see the crate documentation.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(out) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: scene-fixtures <out-dir>");
        return ExitCode::from(2);
    };
    match rg_devtools::fixtures::write_all(&out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("scene-fixtures: {error}");
            ExitCode::FAILURE
        }
    }
}

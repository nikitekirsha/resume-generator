//! `resume-generator`: the command line of the app. `resume-generator mcp [--folder <path>]` is
//! the stdio bridge an agent launches to reach the running app's agent server.

use std::path::PathBuf;
use std::process::ExitCode;

use rg_mcp::{paths, relay};

const USAGE: &str = "usage: resume-generator mcp [--folder <path>]";

fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<PathBuf>, String> {
    if args.next().as_deref() != Some("mcp") {
        return Err(USAGE.to_owned());
    }
    let mut folder = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--folder" => {
                folder = Some(PathBuf::from(args.next().ok_or_else(|| USAGE.to_owned())?));
            }
            _ => return Err(USAGE.to_owned()),
        }
    }
    Ok(folder)
}

fn main() -> ExitCode {
    let folder = match parse(std::env::args().skip(1)) {
        Ok(folder) => folder,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    let Some(folder) = folder.or_else(paths::default_support_folder) else {
        eprintln!("{}", relay::NOT_RUNNING);
        return ExitCode::FAILURE;
    };
    let stream = match relay::connect(&folder) {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match relay::relay(&stream, std::io::stdin(), std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("The connection to Resume Generator was lost: {error}");
            ExitCode::FAILURE
        }
    }
}

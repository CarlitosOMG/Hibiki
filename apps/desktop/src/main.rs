use std::{env, process::ExitCode};

#[cfg(windows)]
mod desktop;

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let lyrics = match (args.next(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some(flag), Some(path), None) if flag == "--lrc" => Some(std::path::PathBuf::from(path)),
        (Some(arg), None, None) if arg == "--version" || arg == "-V" => {
            println!("Hibiki {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("Usage: hibiki [--version | -V | --lrc FILE]");
            return ExitCode::from(2);
        }
    };

    #[cfg(windows)]
    match desktop::run(lyrics) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Failed to start Hibiki: {error}");
            ExitCode::FAILURE
        }
    }

    #[cfg(not(windows))]
    {
        drop(lyrics);
        eprintln!("The desktop window requires Windows.");
        ExitCode::FAILURE
    }
}

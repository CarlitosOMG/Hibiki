use std::{env, process::ExitCode};

#[cfg(windows)]
mod desktop;

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    if let Some(arg) = args.next() {
        if (arg == "--version" || arg == "-V") && args.next().is_none() {
            println!("Hibiki {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        eprintln!("Usage: hibiki [--version | -V]");
        return ExitCode::from(2);
    }

    #[cfg(windows)]
    match desktop::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Failed to start Hibiki: {error}");
            ExitCode::FAILURE
        }
    }

    #[cfg(not(windows))]
    {
        eprintln!("The desktop window requires Windows.");
        ExitCode::FAILURE
    }
}

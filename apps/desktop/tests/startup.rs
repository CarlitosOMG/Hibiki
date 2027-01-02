use std::process::Command;

#[test]
fn version_flags_print_the_workspace_version_and_exit() {
    for flag in ["--version", "-V"] {
        let output = Command::new(env!("CARGO_BIN_EXE_hibiki"))
            .arg(flag)
            .output()
            .expect("Hibiki must start");

        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("Hibiki {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn invalid_arguments_exit_with_usage() {
    for args in [
        vec!["--unknown"],
        vec!["--version", "extra"],
        vec!["--lrc"],
        vec!["--lrc", "a.lrc", "b.lrc"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_hibiki"))
            .args(args)
            .output()
            .expect("Hibiki must start");

        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("Usage:"));
    }
}

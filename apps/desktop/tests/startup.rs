use std::process::Command;

#[test]
fn prints_workspace_version_on_startup() {
    let output = Command::new(env!("CARGO_BIN_EXE_hibiki"))
        .output()
        .expect("Hibiki must start");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("Hibiki {}", env!("CARGO_PKG_VERSION"))
    );
}

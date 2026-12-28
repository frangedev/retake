use std::process::Command;

#[test]
fn missing_arguments_exit_with_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_retake-render"))
        .output()
        .expect("run retake-render");
    assert_eq!(output.status.code(), Some(2));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("usage: retake-render <song folder> <output folder>"));
}

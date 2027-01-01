#![cfg(all(target_os = "linux", debug_assertions))]

#[test]
fn inline_selection_in_a_real_terminal() {
    if allp::execution::privilege::is_effective_root()
        || allp::discovery::path::find_executable("node").is_none()
    {
        eprintln!(
            "Skipping the optional Node.js interface outside a normal user session with Node."
        );
        return;
    }
    let status = std::process::Command::new("python3")
        .args(["tests/picker_pty.py", env!("CARGO_BIN_EXE_allp")])
        .status()
        .expect("run the PTY fixture with Python 3");
    assert!(status.success());
}

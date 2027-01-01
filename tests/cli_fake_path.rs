#![cfg(target_os = "linux")]

use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn temp_dir(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("allp-{name}-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).expect("test temp directory should be created");
    dir
}

fn write_executable(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(&path, body).expect("fake executable should be written");
    let mut permissions = fs::metadata(&path)
        .expect("fake executable metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("fake executable should be chmodded");
}

fn run_allp(path: &Path, args: &[&str]) -> Output {
    run_allp_in(path, Path::new(env!("CARGO_MANIFEST_DIR")), args)
}

fn run_allp_in(path: &Path, current_dir: &Path, args: &[&str]) -> Output {
    run_allp_in_with_env(path, current_dir, args, &[])
}

fn run_allp_in_with_env(
    path: &Path,
    current_dir: &Path,
    args: &[&str],
    envs: &[(&str, &Path)],
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_allp"));
    command
        .args(args)
        .current_dir(current_dir)
        .env("PATH", path)
        .env("ALLP_DISABLE_STANDARD_PATHS", "1")
        .env("ALLP_SELF_UPDATE_TEST_OFFLINE", "1")
        .env("ALLP_SNAPD_SOCKET", path.join("missing-snapd.socket"))
        .env("XDG_CACHE_HOME", path.join("xdg-cache"))
        .env("XDG_STATE_HOME", path.join("xdg-state"))
        .env("XDG_CONFIG_HOME", path.join("xdg-config"))
        .env_remove("ALLP_TEST_SUDO_EXECUTABLE")
        .env("NO_COLOR", "1");
    configure_test_sudo(&mut command, path);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("allp subprocess should run")
}

fn run_allp_pty(path: &Path, args: &[&str], input: &str) -> Output {
    let allp_command = std::iter::once(env!("CARGO_BIN_EXE_allp"))
        .chain(args.iter().copied())
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ");
    let command_line = format!(
        "PATH={} {allp_command}",
        shell_quote(&path.to_string_lossy())
    );
    let mut command = Command::new("/usr/bin/script");
    command
        .args(["-qfec", &command_line, "/dev/null"])
        .env("PATH", path)
        .env("ALLP_DISABLE_STANDARD_PATHS", "1")
        .env("ALLP_SELF_UPDATE_TEST_OFFLINE", "1")
        .env("ALLP_SNAPD_SOCKET", path.join("missing-snapd.socket"))
        .env("XDG_CACHE_HOME", path.join("xdg-cache"))
        .env("XDG_STATE_HOME", path.join("xdg-state"))
        .env("XDG_CONFIG_HOME", path.join("xdg-config"))
        .env_remove("ALLP_TEST_SUDO_EXECUTABLE")
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_test_sudo(&mut command, path);
    let mut child = command.spawn().expect("script should start");
    child
        .stdin
        .as_mut()
        .expect("stdin should be piped")
        .write_all(input.as_bytes())
        .expect("test input should be written");
    child
        .wait_with_output()
        .expect("script child should complete")
}

fn run_allp_pty_with_tui(path: &Path, args: &[&str], input: &str) -> Output {
    let allp_command = std::iter::once(env!("CARGO_BIN_EXE_allp"))
        .chain(args.iter().copied())
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ");
    let command_line = format!(
        "PATH={} {allp_command}",
        shell_quote(&path.to_string_lossy())
    );
    let mut command = Command::new("/usr/bin/script");
    command
        .args(["-qfec", &command_line, "/dev/null"])
        .env("PATH", path)
        .env("ALLP_DISABLE_STANDARD_PATHS", "1")
        .env("ALLP_SELF_UPDATE_TEST_OFFLINE", "1")
        .env("ALLP_SNAPD_SOCKET", path.join("missing-snapd.socket"))
        .env("XDG_CACHE_HOME", path.join("xdg-cache"))
        .env("XDG_STATE_HOME", path.join("xdg-state"))
        .env("XDG_CONFIG_HOME", path.join("xdg-config"))
        .env("TERM", "xterm-256color")
        .env_remove("NO_COLOR")
        .env_remove("ALLP_TEST_SUDO_EXECUTABLE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_test_sudo(&mut command, path);
    let mut child = command.spawn().expect("script should start");
    child
        .stdin
        .as_mut()
        .expect("stdin should be piped")
        .write_all(input.as_bytes())
        .expect("test input should be written");
    child
        .wait_with_output()
        .expect("script child should complete")
}

/// Starts a TUI run without preloading terminal input, then supplies the input
/// only after a fake sudo password prompt is visibly rendered on the PTY.
///
/// This models the ownership boundary that matters here: the preflight sudo
/// prompt owns the terminal before live progress starts; a progress renderer must
/// never be able to consume or obscure that password input.
fn run_allp_pty_with_tui_after_prompt(
    path: &Path,
    args: &[&str],
    prompt: &str,
    input: &str,
) -> Output {
    let allp_command = std::iter::once(env!("CARGO_BIN_EXE_allp"))
        .chain(args.iter().copied())
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ");
    let command_line = format!(
        "PATH={} {allp_command}",
        shell_quote(&path.to_string_lossy())
    );
    let mut command = Command::new("/usr/bin/script");
    command
        .args(["-qfec", &command_line, "/dev/null"])
        .env("PATH", path)
        .env("ALLP_DISABLE_STANDARD_PATHS", "1")
        .env("ALLP_SELF_UPDATE_TEST_OFFLINE", "1")
        .env("ALLP_SNAPD_SOCKET", path.join("missing-snapd.socket"))
        .env("XDG_CACHE_HOME", path.join("xdg-cache"))
        .env("XDG_STATE_HOME", path.join("xdg-state"))
        .env("XDG_CONFIG_HOME", path.join("xdg-config"))
        .env("TERM", "xterm-256color")
        .env_remove("NO_COLOR")
        .env_remove("ALLP_TEST_SUDO_EXECUTABLE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_test_sudo(&mut command, path);

    let mut child = command.spawn().expect("script should start");
    let mut child_stdout = child.stdout.take().expect("script stdout should be piped");
    let mut child_stderr = child.stderr.take().expect("script stderr should be piped");
    let prompt = prompt.to_owned();
    let (prompt_seen, prompt_ready) = mpsc::channel();
    let stdout_reader = thread::spawn(move || {
        let mut output = Vec::new();
        let mut buffer = [0; 1024];
        let mut notified = false;
        loop {
            let bytes_read = child_stdout
                .read(&mut buffer)
                .expect("script stdout should be readable");
            if bytes_read == 0 {
                break;
            }
            output.extend_from_slice(&buffer[..bytes_read]);
            if !notified && String::from_utf8_lossy(&output).contains(&prompt) {
                let _ = prompt_seen.send(());
                notified = true;
            }
        }
        output
    });
    let stderr_reader = thread::spawn(move || {
        let mut output = Vec::new();
        child_stderr
            .read_to_end(&mut output)
            .expect("script stderr should be readable");
        output
    });

    if let Err(error) = prompt_ready.recv_timeout(Duration::from_secs(5)) {
        let _ = child.kill();
        let _ = child.wait();
        let stdout = stdout_reader.join().unwrap_or_default();
        let stderr = stderr_reader.join().unwrap_or_default();
        panic!(
            "fake sudo password prompt was not rendered ({error}); stdout: {}; stderr: {}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        );
    }
    child
        .stdin
        .as_mut()
        .expect("script stdin should be piped")
        .write_all(input.as_bytes())
        .expect("password input should be written after the prompt");
    child
        .stdin
        .as_mut()
        .expect("script stdin should be piped")
        .flush()
        .expect("password input should be flushed");
    drop(child.stdin.take());

    let status = child.wait().expect("script child should complete");
    let stdout = stdout_reader.join().expect("stdout reader should complete");
    let stderr = stderr_reader.join().expect("stderr reader should complete");
    Output {
        status,
        stdout,
        stderr,
    }
}

fn run_allp_with_live_self_update(path: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_allp"));
    command
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("PATH", path)
        .env("ALLP_DISABLE_STANDARD_PATHS", "1")
        .env("ALLP_SNAPD_SOCKET", path.join("missing-snapd.socket"))
        .env("XDG_CACHE_HOME", path.join("xdg-cache"))
        .env("XDG_STATE_HOME", path.join("xdg-state"))
        .env("XDG_CONFIG_HOME", path.join("xdg-config"))
        .env_remove("ALLP_TEST_SUDO_EXECUTABLE")
        .env("NO_COLOR", "1");
    configure_test_sudo(&mut command, path);
    command.output().expect("allp subprocess should run")
}

fn configure_test_sudo(command: &mut Command, path: &Path) {
    let sudo = path.join("sudo");
    if sudo.is_file() {
        command.env("ALLP_TEST_SUDO_EXECUTABLE", sudo);
    }
}

fn shell_quote(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-._/:=@+".contains(character))
    {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn global_verbose_is_distinct_from_version_and_works_before_subcommand() {
    let dir = temp_dir("global-verbose");
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);
    let unrelated_probe = dir.join("unrelated-flatpak-probe");

    let long = run_allp(
        &dir,
        &[
            "--verbose",
            "update",
            "--from",
            "apt",
            "--dry-run",
            "--skip-self-update",
        ],
    );
    let short = run_allp(
        &dir,
        &[
            "-v",
            "update",
            "--from",
            "apt",
            "--dry-run",
            "--skip-self-update",
        ],
    );
    let version = run_allp(&dir, &["--version"]);
    write_executable(
        &dir,
        "flatpak",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' invoked >> '{}'\nexit 0\n",
            unrelated_probe.display()
        ),
    );
    let doctor = run_allp(&dir, &["--verbose", "doctor", "homebrew", "--no-color"]);

    assert!(long.status.success(), "stderr: {}", stderr(&long));
    assert!(short.status.success(), "stderr: {}", stderr(&short));
    assert!(version.status.success(), "stderr: {}", stderr(&version));
    assert!(doctor.status.success(), "stderr: {}", stderr(&doctor));
    let doctor_output = stdout(&doctor);
    assert!(doctor_output.contains("\nHomebrew\n"));
    assert!(!doctor_output.contains("\nSnap\n"));
    assert!(!doctor_output.contains("\nFlatpak\n"));
    assert!(!doctor_output.contains("  APT"));
    assert!(!doctor_output.contains("apt-get"));
    assert!(
        !unrelated_probe.exists(),
        "scoped Homebrew doctor must not invoke Flatpak probes"
    );
    let short_version = format!("allp {}", env!("CARGO_PKG_VERSION"));
    assert!(stdout(&version).starts_with(&short_version));
    assert!(!stdout(&long).starts_with(&short_version));
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn normalized_stdout(output: &Output) -> String {
    stdout(output).replace("\r\n", "\n")
}

fn install_fake_sudo_marker(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "sudo",
        &format!(
            r#"#!/bin/sh
printf '%s\n' sudo >> '{marker}'
if [ "$1" = "-v" ]; then
  exit 0
fi
if [ "$1" = "-n" ]; then
  shift
fi
if [ "$1" = "-v" ]; then
  exit 0
fi
if [ "$1" = "--" ]; then
  shift
fi
exec "$@"
"#
        ),
    );
}

fn install_fake_sudo_trace(dir: &Path, trace: &Path, validation_exit: i32) {
    let trace = trace.display();
    write_executable(
        dir,
        "sudo",
        &format!(
            r#"#!/bin/sh
printf '%s\n' "$*" >> '{trace}'
if [ "$1" = "-v" ]; then
  exit {validation_exit}
fi
if [ "$1" = "-n" ]; then
  shift
fi
if [ "$1" = "-v" ]; then
  exit 0
fi
if [ "$1" = "--" ]; then
  shift
fi
exec "$@"
"#
        ),
    );
}

/// A strict fake sudo used for the pre-TUI authentication boundary.  It only
/// accepts a password from the controlling terminal and records the terminal
/// mode seen by the interactive `sudo -v` invocation.
fn install_fake_sudo_password_prompt(dir: &Path, trace: &Path, tty_trace: &Path) {
    let trace = trace.display();
    let tty_trace = tty_trace.display();
    write_executable(
        dir,
        "sudo",
        &format!(
            r#"#!/bin/sh
printf 'argv:%s\n' "$*" >> '{trace}'
if [ "$1" = "-v" ]; then
  if ! {{ [ -t 0 ] && [ -t 1 ] && [ -t 2 ]; }}; then
    printf '%s\n' 'interactive-stdio-not-a-tty' >> '{trace}'
    exit 99
  fi
  printf '%s\n' 'interactive-stdio-is-a-tty' >> '{trace}'
  /usr/bin/stty -a </dev/tty > '{tty_trace}'
  printf '%s\n' 'ALLP_TEST_SUDO_PASSWORD_PROMPT' >/dev/tty
  IFS= read -r password </dev/tty || exit 1
  printf '%s\n' 'password-read-from-tty' >> '{trace}'
  exit 0
fi
if [ "$1" = "-n" ] && [ "$2" = "-v" ]; then
  exit 0
fi
if [ "$1" = "-n" ] && [ "$2" = "--" ]; then
  shift 2
  exec "$@"
fi
printf '%s\n' 'ALLP_TEST_UNEXPECTED_INTERACTIVE_CHILD_PROMPT' >/dev/tty
exit 1
"#
        ),
    );
}

/// A stateful fake sudo that lets the first privileged operation run, reports
/// an expired credential on the next `sudo -n -v`, then requires a second
/// interactive `sudo -v` before allowing the remaining children.
fn install_fake_sudo_expiring_session(
    dir: &Path,
    trace: &Path,
    tty_trace: &Path,
    reauthentication_exit: i32,
) {
    install_fake_sudo_expiring_session_with_diagnostic(
        dir,
        trace,
        tty_trace,
        reauthentication_exit,
        "sudo: a password is required",
        1,
    );
}

fn install_fake_sudo_expiring_session_with_diagnostic(
    dir: &Path,
    trace: &Path,
    tty_trace: &Path,
    reauthentication_exit: i32,
    expiry_diagnostic: &str,
    successful_validations: usize,
) {
    let trace = trace.display();
    let tty_trace = tty_trace.display();
    let initial_auth = dir.join("sudo-initial-auth").display().to_string();
    let first_validation = dir.join("sudo-first-validation").display().to_string();
    let reauthenticated = dir.join("sudo-reauthenticated").display().to_string();
    write_executable(
        dir,
        "sudo",
        &format!(
            r#"#!/bin/sh
printf 'argv:%s\n' "$*" >> '{trace}'
if [ "$1" = "-v" ]; then
  if [ -f '{initial_auth}' ]; then
    if ! {{ [ -t 0 ] && [ -t 1 ] && [ -t 2 ]; }}; then
      printf '%s\n' 'reauth-stdio-not-a-tty' >> '{trace}'
      exit 99
    fi
    printf '%s\n' 'reauth-stdio-is-a-tty' >> '{trace}'
    /usr/bin/stty -a </dev/tty > '{tty_trace}'
    printf '%s\n' 'ALLP_TEST_SUDO_REAUTH_PROMPT' >/dev/tty
    IFS= read -r password </dev/tty || exit 1
    printf '%s\n' 'reauth-password-read-from-tty' >> '{trace}'
    if [ {reauthentication_exit} -ne 0 ]; then
      exit {reauthentication_exit}
    fi
    : > '{reauthenticated}'
  else
    printf '%s\n' 'initial-authenticated' >> '{trace}'
    : > '{initial_auth}'
  fi
  exit 0
fi
if [ "$1" = "-n" ] && [ "$2" = "-v" ]; then
  if [ -f '{reauthenticated}' ]; then
    printf '%s\n' 'validation-after-reauthenticated' >> '{trace}'
    exit 0
  fi
  validations=0
  if [ -f '{first_validation}' ]; then
    IFS= read -r validations < '{first_validation}'
  fi
  if [ "$validations" -ge {successful_validations} ]; then
    printf '%s\n' 'credential-expired' >> '{trace}'
    printf '%s\n' '{expiry_diagnostic}' >&2
    exit 1
  fi
  printf '%s\n' 'first-validation-ok' >> '{trace}'
  printf '%s\n' "$((validations + 1))" > '{first_validation}'
  exit 0
fi
if [ "$1" = "-n" ] && [ "$2" = "--" ]; then
  shift 2
  exec "$@"
fi
printf '%s\n' 'ALLP_TEST_UNEXPECTED_INTERACTIVE_CHILD_PROMPT' >/dev/tty
exit 1
"#
        ),
    );
}

fn install_fake_apt(dir: &Path, marker: &Path, update_exit: i32, search_exit: i32) {
    let marker = marker.display();
    write_executable(
        dir,
        "apt-get",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-o" ]; then
  shift 2
fi
if [ "$1" = "update" ]; then
  printf '%s\n' apt-update >> '{marker}'
  exit {update_exit}
fi
if [ "$1" = "install" ] || [ "$1" = "remove" ]; then
  printf '%s\n' "$*" >> '{marker}'
  exit 0
fi
exit 0
"#
        ),
    );

    let mut fuzzy_lines = String::new();
    for index in 0..40 {
        fuzzy_lines.push_str(&format!(
            "printf '%s\\n' 'libtest-requires-git-{index}-perl - weak library match'\n"
        ));
    }

    write_executable(
        dir,
        "apt-cache",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "search" ]; then
  if [ {search_exit} -ne 0 ]; then
    printf '%s\n' 'search failed' >&2
    exit {search_exit}
  fi
  printf '%s\n' 'git - fast version control'
  printf '%s\n' 'git-scm - related source control tools'
  printf '%s\n' 'git-cola - graphical git client'
{fuzzy_lines}  exit 0
fi
if [ "$1" = "policy" ]; then
  printf '%s\n' '  Candidate: 1.0'
  exit 0
fi
if [ "$1" = "show" ]; then
  printf '%s\n' 'Package: git' 'Version: 1.0' 'Architecture: amd64' 'Homepage: https://git-scm.com/' 'Filename: pool/main/g/git.deb' 'Description: fast version control'
  exit 0
fi
exit 0
"#
        ),
    );

    write_executable(
        dir,
        "dpkg-query",
        r#"#!/bin/sh
if [ "$#" -gt 2 ]; then
  exit 1
fi
printf '%s\n' 'installed	git	1.0' 'installed	code	2.0' 'config-files	removed-fixture	1.0'
"#,
    );
}

fn install_fake_flatpak_bootstrap_provider(dir: &Path, marker: &Path) {
    install_fake_apt(dir, marker, 0, 0);
    install_fake_sudo_marker(dir, marker);
    let marker = marker.display();
    let flatpak = dir.join("flatpak");
    write_executable(
        dir,
        "apt-get",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "install" ] && [ "$2" = "flatpak" ]; then
  printf '%s\n' 'bootstrap-flatpak' >> '{marker}'
  printf '%s\n' '#!/bin/sh' \
    'if [ "$1" = "--version" ]; then printf "%s\\n" "Flatpak 1.14.0"; exit 0; fi' \
    'if [ "$1" = "remotes" ]; then printf "%s\\n" "remotes-probed" >> "{marker}"; exit 0; fi' \
    'if [ "$1" = "remote-add" ]; then printf "%s\\n" "remote-added" >> "{marker}"; exit 0; fi' \
    'exit 0' > '{flatpak}'
  /bin/chmod 755 '{flatpak}'
  exit 0
fi
exit 0
"#,
            flatpak = flatpak.display()
        ),
    );
}

fn install_fake_apt_installed(dir: &Path, marker: &Path) {
    install_fake_apt(dir, marker, 0, 0);
    write_executable(
        dir,
        "dpkg-query",
        r#"#!/bin/sh
if [ "$#" -gt 2 ]; then
  printf '%s\n' 'install ok installed	1.0'
  exit 0
fi
printf '%s\n' 'installed	git	1.0'
"#,
    );
}

fn install_fake_apt_busy(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "apt-get",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-o" ]; then
  shift 2
fi
if [ "$1" = "install" ]; then
  printf '%s\n' "apt-busy $*" >> '{marker}'
  printf '%s\n' 'E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 7515 (packagekitd)' >&2
  printf '%s\n' 'E: Unable to acquire the dpkg frontend lock' >&2
  exit 100
fi
exit 0
"#
        ),
    );
    write_executable(
        dir,
        "apt-cache",
        r#"#!/bin/sh
if [ "$1" = "search" ]; then
  printf '%s\n' 'git - fast version control'
  exit 0
fi
if [ "$1" = "policy" ]; then
  printf '%s\n' '  Candidate: 1.0'
  exit 0
fi
exit 0
"#,
    );
    write_executable(
        dir,
        "dpkg-query",
        r#"#!/bin/sh
if [ "$#" -gt 2 ]; then
  exit 1
fi
printf '%s\n' 'installed	git	1.0'
"#,
    );
}

fn install_fake_apt_phased_upgrade(dir: &Path, marker: &Path) {
    install_fake_apt(dir, marker, 0, 0);
    let marker = marker.display();
    write_executable(
        dir,
        "apt-get",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-o" ]; then
  shift 2
fi
if [ "$1" = "update" ]; then
  printf '%s\n' "apt update native output"
  printf '%s\n' "apt-update args=$*" >> '{marker}'
  exit 0
fi
if [ "$1" = "upgrade" ]; then
  printf '%s\n' "apt-upgrade args=$*" >> '{marker}'
  printf '%s\n' 'Reading package lists...'
  printf '%s\n' 'Building dependency tree...'
  printf '%s\n' 'Calculating upgrade...'
  printf '%s\n' 'The following upgrades have been deferred due to phasing:'
  printf '%s\n' '  python3-software-properties'
  printf '%s\n' '  software-properties-common'
  printf '%s\n' '  software-properties-gtk'
  printf '%s\n' 'The following packages will be upgraded:'
  printf '%s\n' '  curl'
  printf '%s\n' '1 upgraded, 0 newly installed, 0 to remove and 3 not upgraded.'
  exit 0
fi
if [ "$1" = "install" ] || [ "$1" = "remove" ]; then
  printf '%s\n' "$*" >> '{marker}'
  exit 0
fi
exit 0
"#
        ),
    );
}

fn install_fake_apt_failed_refresh(dir: &Path, marker: &Path) {
    install_fake_apt(dir, marker, 100, 0);
    let marker = marker.display();
    write_executable(
        dir,
        "apt-get",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-o" ]; then shift 2; fi
if [ "$1" = "update" ]; then
  printf '%s\n' apt-update >> '{marker}'
  printf '%s\n' 'E: Failed to fetch https://downloads.example.invalid/repo  403 Forbidden' >&2
  exit 100
fi
if [ "$1" = "upgrade" ]; then
  printf '%s\n' "apt-upgrade $*" >> '{marker}'
  printf '%s\n' '0 upgraded, 0 newly installed, 0 to remove and 0 not upgraded.'
  exit 0
fi
exit 0
"#
        ),
    );
}

fn install_fake_homebrew(
    dir: &Path,
    marker: &Path,
    update_if_needed_supported: bool,
    update_exit: i32,
    before_json: &str,
    after_json: &str,
) {
    let prefix = dir.display();
    let marker = marker.display();
    let counter = dir.join("brew-outdated-count");
    write_executable(
        dir,
        "brew",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then printf '%s\n' 'Homebrew 4.6.0'; exit 0; fi
if [ "$1" = "--prefix" ]; then printf '%s\n' '{prefix}'; exit 0; fi
if [ "$1" = "help" ] && [ "$2" = "update-if-needed" ]; then exit {help_exit}; fi
if [ "$1" = "update-if-needed" ]; then
  printf '%s\n' "update-if-needed HOME=$HOME USER=$USER" >> '{marker}'
  if [ {update_exit} -eq 11 ]; then
    printf '%s\n' 'Error: Another `brew update` process is already running.' >&2
    exit 1
  fi
  exit {update_exit}
fi
if [ "$1" = "outdated" ]; then
  printf '%s\n' "outdated no_auto=$HOMEBREW_NO_AUTO_UPDATE" >> '{marker}'
  if [ -f '{counter}' ]; then
    printf '%s\n' '{after_json}'
  else
    /usr/bin/touch '{counter}'
    printf '%s\n' '{before_json}'
  fi
  exit 0
fi
if [ "$1" = "upgrade" ]; then
  printf '%s\n' "upgrade no_auto=$HOMEBREW_NO_AUTO_UPDATE args=$*" >> '{marker}'
  exit 0
fi
exit 0
"#,
            counter = counter.display(),
            help_exit = if update_if_needed_supported { 0 } else { 1 }
        ),
    );
}

fn install_fake_snap(dir: &Path, marker: &Path, refresh_exit: i32) {
    let marker = marker.display();
    write_executable(
        dir,
        "snap",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "find" ]; then
  printf '%s\n' 'Name Version Publisher Notes Summary'
  printf '%s\n' 'git-scm 1.0 publisher - related source control tools'
  printf '%s\n' 'git-cola 2.0 publisher - graphical git client'
  exit 0
fi
if [ "$1" = "version" ]; then
  printf '%s\n' 'snap 2.0' 'snapd 2.0'
  exit 0
fi
if [ "$1" = "refresh" ]; then
  if [ {refresh_exit} -eq 0 ]; then
    printf '%s\n' 'All snaps up to date.'
  fi
  printf '%s\n' snap-refresh >> '{marker}'
  exit {refresh_exit}
fi
if [ "$1" = "list" ]; then
  printf '%s\n' 'Name Version Rev Tracking Publisher Notes'
  printf '%s\n' 'git-scm 1.0 1 latest/stable publisher -'
  exit 0
fi
if [ "$1" = "info" ]; then
  printf '%s\n' 'name: git-scm' 'version: 1.0' 'summary: related source control tools'
  exit 0
fi
exit 0
"#
        ),
    );
}

fn install_fake_snap_catalog(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "snap",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "version" ]; then
  printf '%s\n' 'snap 2.0' 'snapd 2.0'
  exit 0
fi
if [ "$1" = "find" ]; then
  printf '%s\n' 'Name Version Publisher Notes Summary'
  case "$2" in
    pycharm) printf '%s\n' 'pycharm 2026.1.4 JetBrains** - Python IDE' ;;
    strict-app) printf '%s\n' 'strict-app 1.0 Example - strict app' ;;
    stale-snap) printf '%s\n' 'stale-snap 1.0 Example - stale result' ;;
    edge-only) printf '%s\n' 'edge-only 2.0 Example - edge only app' ;;
    wrong-arch) printf '%s\n' 'wrong-arch 1.0 Example - unsupported architecture' ;;
    installed-app) printf '%s\n' 'installed-app 1.0 Example - installed app' ;;
    display-title) printf '%s\n' 'display-title 1.0 Example - display title app' ;;
    multi-stable) printf '%s\n' 'multi-stable 1.0 Example - multiple stable tracks' ;;
    warn-stderr) printf '%s\n' 'warn-stderr 1.0 Example - warning app' ;;
    fail-stderr) printf '%s\n' 'fail-stderr 1.0 Example - native stderr failure' ;;
    fail-stdout) printf '%s\n' 'fail-stdout 1.0 Example - native stdout failure' ;;
    parse-bad) printf '%s\n' 'parse-bad 1.0 Example - malformed metadata' ;;
    signal-kill) printf '%s\n' 'signal-kill 1.0 Example - signal termination' ;;
    *) printf '%s\n' "$2 1.0 Example - generic snap" ;;
  esac
  exit 0
fi
if [ "$1" = "info" ]; then
  case "$2" in
    pycharm)
      printf '%s\n' \
        'name: pycharm' \
        'title: PyCharm' \
        'summary: Python IDE' \
        'publisher: JetBrains**' \
        'version: 2026.1.4' \
        'confinement: classic' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  latest/stable: 2026.1.4 2026-06-01 (123) 800MB classic'
      exit 0
      ;;
    strict-app)
      printf '%s\n' \
        'name: strict-app' \
        'title: Strict App' \
        'summary: Strictly confined app' \
        'publisher: Example' \
        'version: 1.0' \
        'confinement: strict' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  latest/stable: 1.0 2026-06-01 (10) 50MB strict'
      exit 0
      ;;
    stale-snap)
      printf '%s\n' 'error: snap "stale-snap" not found' >&2
      exit 1
      ;;
    edge-only)
      printf '%s\n' \
        'name: edge-only' \
        'title: Edge Only' \
        'summary: No stable release' \
        'publisher: Example' \
        'version: 2.0' \
        'confinement: strict' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  latest/edge: 2.0 2026-06-01 (20) 50MB strict'
      exit 0
      ;;
    wrong-arch)
      printf '%s\n' \
        'name: wrong-arch' \
        'title: Wrong Arch' \
        'summary: Unsupported architecture' \
        'publisher: Example' \
        'version: 1.0' \
        'confinement: strict' \
        'architectures: riscv64' \
        'channels:' \
        '  latest/stable: 1.0 2026-06-01 (30) 50MB strict'
      exit 0
      ;;
    installed-app)
      printf '%s\n' \
        'name: installed-app' \
        'title: Installed App' \
        'summary: Already installed app' \
        'publisher: Example' \
        'version: 1.1' \
        'confinement: strict' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  latest/stable: 1.1 2026-06-01 (11) 50MB strict'
      exit 0
      ;;
    display-title)
      printf '%s\n' \
        'name: canonical-title' \
        'title: Display Title' \
        'summary: Canonical name differs from display title' \
        'publisher: Example' \
        'version: 1.0' \
        'confinement: strict' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  latest/stable: 1.0 2026-06-01 (12) 50MB strict'
      exit 0
      ;;
    multi-stable)
      printf '%s\n' \
        'name: multi-stable' \
        'title: Multi Stable' \
        'summary: Multiple stable tracks' \
        'publisher: Example' \
        'version: 1.0' \
        'confinement: strict' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  1/stable: 1.0 2026-06-01 (13) 50MB strict' \
        '  2/stable: 2.0 2026-06-01 (14) 50MB strict'
      exit 0
      ;;
    warn-stderr)
      printf '%s\n' 'warning: using cached Snap metadata' >&2
      printf '%s\n' \
        'name: warn-stderr' \
        'title: Warning App' \
        'summary: Valid metadata with warning' \
        'publisher: Example' \
        'version: 1.0' \
        'confinement: strict' \
        'architectures: amd64, arm64' \
        'channels:' \
        '  latest/stable: 1.0 2026-06-01 (15) 50MB strict'
      exit 0
      ;;
    fail-stderr)
      printf '%s\n' 'native stderr validation failure' >&2
      exit 2
      ;;
    fail-stdout)
      printf '%s\n' 'native stdout validation failure'
      exit 3
      ;;
    parse-bad)
      printf '%s\n' 'this is not snap metadata'
      exit 0
      ;;
    signal-kill)
      kill -TERM $$
      ;;
  esac
fi
if [ "$1" = "list" ]; then
  if [ "$2" = "installed-app" ]; then
    printf '%s\n' 'Name Version Rev Tracking Publisher Notes'
    printf '%s\n' 'installed-app 1.0 10 latest/beta Example -'
    exit 0
  fi
  printf '%s\n' 'error: no matching snaps installed' >&2
  exit 1
fi
if [ "$1" = "install" ]; then
  printf '%s\n' "$*" >> '{marker}'
  exit 0
fi
if [ "$1" = "refresh" ]; then
  exit 0
fi
exit 1
"#
        ),
    );
}

fn install_fake_snap_retry_search(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "snap",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "version" ]; then
  printf '%s\n' 'snap 2.0' 'snapd 2.0'
  exit 0
fi
if [ "$1" = "find" ]; then
  printf '%s\n' find >> '{marker}'
  count=$(wc -l < '{marker}')
  printf '%s\n' 'Name Version Publisher Notes Summary'
  if [ "$count" -eq 1 ]; then
    printf '%s\n' 'pycharm-stale 1.0 Example - first search result'
  else
    printf '%s\n' 'pycharm-fresh 1.0 Example - second search result'
  fi
  exit 0
fi
if [ "$1" = "info" ]; then
  printf '%s\n' 'native stderr validation failure' >&2
  exit 2
fi
if [ "$1" = "list" ]; then
  printf '%s\n' 'error: no matching snaps installed' >&2
  exit 1
fi
exit 1
"#
        ),
    );
}

fn install_fake_flatpak(dir: &Path) {
    write_executable(
        dir,
        "flatpak",
        r#"#!/bin/sh
if [ "$1" = "list" ]; then
  printf '%s\n' 'com.visualstudio.Code	Visual Studio Code	1.0	stable	flathub	user'
  exit 0
fi
if [ "$1" = "remotes" ]; then
  printf '%s\n' 'Name	URL'
  if [ "$2" != "--system" ]; then
    printf '%s\n' 'flathub	https://flathub.org/repo/'
  fi
  exit 0
fi
if [ "$1" = "search" ]; then
  printf '%s\n' 'Application	Name	Description	Version	Branch	Remotes'
  if [ "$2" = "telegram" ]; then
    printf '%s\n' 'org.telegram.desktop	Telegram Desktop	Fast messaging app	5.0	stable	flathub'
  else
    printf '%s\n' 'com.visualstudio.Code	Visual Studio Code	Code editor	1.0	stable	flathub'
  fi
  exit 0
fi
if [ "$1" = "info" ]; then
  printf '%s\n' 'Name: Visual Studio Code' 'Ref: com.visualstudio.Code' 'Version: 1.0'
  exit 0
fi
if [ "$1" = "update" ]; then
  printf '%s\n' 'Looking for updates...'
  printf '%s\n' 'Nothing to do.'
  exit 0
fi
exit 0
"#,
    );
}

fn install_fake_flatpak_no_remotes(dir: &Path) {
    write_executable(
        dir,
        "flatpak",
        r#"#!/bin/sh
if [ "$1" = "remotes" ]; then
  printf '%s\n' 'Name	URL'
  exit 0
fi
if [ "$1" = "search" ]; then
  printf '%s\n' 'search should not run without remotes' >&2
  exit 2
fi
exit 0
"#,
    );
}

fn install_fake_flatpak_search_failure(dir: &Path) {
    write_executable(
        dir,
        "flatpak",
        r#"#!/bin/sh
if [ "$1" = "remotes" ]; then
  printf '%s\n' 'Name	URL'
  if [ "$2" != "--system" ]; then
    printf '%s\n' 'flathub	https://flathub.org/repo/'
  fi
  exit 0
fi
if [ "$1" = "search" ]; then
  printf '%s\n' 'remote flathub is temporarily unavailable' >&2
  exit 1
fi
exit 0
"#,
    );
}

fn install_fake_flatpak_with_marker(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "flatpak",
        &format!(
            r#"#!/bin/sh
printf '%s\n' "$*" >> '{marker}'
if [ "$1" = "remotes" ]; then
  printf '%s\n' 'Name	URL'
  if [ "$2" != "--system" ]; then
    printf '%s\n' 'flathub	https://flathub.org/repo/'
  fi
  exit 0
fi
if [ "$1" = "search" ]; then
  printf '%s\n' 'Application	Name	Description	Version	Branch	Remotes'
  printf '%s\n' 'org.telegram.desktop	Telegram Desktop	Fast messaging app	5.0	stable	flathub'
  exit 0
fi
exit 0
"#
        ),
    );
}

fn install_fake_linux_family_commands(dir: &Path) {
    for name in ["zypper", "apk", "emerge", "eopkg", "swupd"] {
        write_executable(
            dir,
            name,
            r#"#!/bin/sh
printf '%s\n' 'git - fake package'
exit 0
"#,
        );
    }
    for name in ["xbps-query", "xbps-install", "xbps-remove"] {
        write_executable(
            dir,
            name,
            r#"#!/bin/sh
printf '%s\n' 'git - fake package'
exit 0
"#,
        );
    }
}

fn install_fake_brew(dir: &Path) {
    write_executable(
        dir,
        "brew",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf '%s\n' 'Homebrew 4.6.0'
  exit 0
fi
if [ "$1" = "--prefix" ]; then
  printf '%s\n' '{}'
  exit 0
fi
if [ "$1" = "search" ]; then
  printf '%s\n' 'git'
  exit 0
fi
if [ "$1" = "list" ]; then
  printf '%s\n' 'git 2.0'
  exit 0
fi
if [ "$1" = "info" ]; then
  printf '%s\n' 'git: stable 2.0' 'distributed revision control'
  exit 0
fi
if [ "$1" = "install" ] || [ "$1" = "uninstall" ]; then
  exit 0
fi
if [ "$1" = "update" ] || [ "$1" = "upgrade" ]; then
  exit 0
fi
exit 0
"#,
            dir.display()
        ),
    );
}

fn install_fake_python(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "python3",
        &r#"#!/bin/sh
if [ "$1" = "-m" ] && [ "$2" = "pip" ]; then
  shift 2
  if [ "$1" = "list" ] && [ "$2" = "--outdated" ]; then
    printf '%s\n' '[{"name":"requests","version":"2.31.0","latest_version":"2.32.4"}]'
    exit 0
  fi
  if [ "$1" = "install" ] && [ "$2" = "--upgrade" ]; then
    printf '%s\n' "$*" >> '__MARKER__'
    exit 0
  fi
fi
exit 0
"#
        .replace("__MARKER__", &marker.to_string()),
    );
    write_executable(
        dir,
        "pip",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "index" ]; then
  printf '%s\n' 'openai (1.0.0)'
  printf '%s\n' 'Available versions: 1.0.0'
  exit 0
fi
if [ "$1" = "list" ]; then
  printf '%s\n' 'openai==1.0.0'
  exit 0
fi
if [ "$1" = "show" ]; then
  printf '%s\n' 'Name: openai' 'Version: 1.0.0' 'Summary: OpenAI API client'
  exit 0
fi
if [ "$1" = "install" ] || [ "$1" = "uninstall" ]; then
  printf '%s\n' "$*" >> '{marker}'
  exit 0
fi
exit 0
"#
        ),
    );
    write_executable(
        dir,
        "pipx",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "list" ] && [ "$2" = "--json" ]; then
  printf '%s\n' '{{"venvs":{{"black":{{}}}}}}'
  exit 0
fi
printf '%s\n' "pipx $*" >> '{marker}'
exit 0
"#
        ),
    );
    write_executable(
        dir,
        "uv",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "tool" ] && [ "$2" = "list" ] && [ "$#" -eq 2 ]; then
  printf '%s\n' 'ruff v0.15.0' '- ruff'
  exit 0
fi
printf '%s\n' "uv $*" >> '{marker}'
exit 0
"#
        ),
    );
}

fn install_fake_python_runtime_only(dir: &Path) {
    write_executable(
        dir,
        "python3",
        r#"#!/bin/sh
if [ "$1" = "-m" ] && [ "$2" = "pip" ]; then
  printf '%s\n' 'No module named pip' >&2
  exit 1
fi
exit 0
"#,
    );
}

fn install_fake_node_up_to_date(dir: &Path) {
    write_executable(
        dir,
        "npm",
        r#"#!/bin/sh
if [ "$1" = "search" ]; then
  printf '%s\n' '[]'
  exit 0
fi
if [ "$1" = "outdated" ]; then
  printf '%s\n' '{}'
  exit 0
fi
if [ "$1" = "--version" ]; then
  printf '%s\n' '11.9.0'
  exit 0
fi
if [ "$1" = "config" ] && [ "$2" = "get" ] && [ "$3" = "prefix" ]; then
  pwd
  exit 0
fi
if [ "$1" = "list" ]; then
  printf '%s\n' '{"dependencies":{}}'
  exit 0
fi
if [ "$1" = "view" ]; then
  printf '%s\n' '{}'
  exit 0
fi
exit 0
"#,
    );
}

fn install_fake_nvm_node_runtime(root: &Path) -> PathBuf {
    let bin = root.join(".nvm/versions/node/v20.11.1/bin");
    fs::create_dir_all(&bin).expect("fake nvm bin should be created");
    install_fake_node_up_to_date(&bin);
    write_executable(
        &bin,
        "node",
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf '%s\n' 'v20.11.1'
  exit 0
fi
exit 0
"#,
    );
    write_executable(
        &bin,
        "corepack",
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf '%s\n' '0.31.0'
  exit 0
fi
exit 0
"#,
    );
    bin
}

fn install_fake_unknown_node_runtime(dir: &Path) {
    install_fake_node_up_to_date(dir);
    write_executable(
        dir,
        "node",
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf '%s\n' 'v22.0.0'
  exit 0
fi
exit 0
"#,
    );
}

fn install_fake_node(dir: &Path, marker: &Path) {
    let marker = marker.display();
    let prefix = dir.display();
    write_executable(
        dir,
        "npm",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "search" ]; then
  if [ "$2" = "homebrew" ] || [ "$2" = "Homebrew" ]; then
    printf '%s\n' '[{{"name":"homebrew","version":"0.0.1","description":"Unrelated npm package"}}]'
    exit 0
  fi
  printf '%s\n' '[{{"name":"typescript","version":"5.0.0","description":"TypeScript language"}}]'
  exit 0
fi
if [ "$1" = "--version" ]; then
  printf '%s\n' '11.9.0'
  exit 0
fi
if [ "$1" = "config" ] && [ "$2" = "get" ] && [ "$3" = "prefix" ]; then
  printf '%s\n' '{prefix}'
  exit 0
fi
if [ "$1" = "list" ]; then
  printf '%s\n' '{{"dependencies":{{"typescript":{{"version":"5.0.0"}}}}}}'
  exit 0
fi
if [ "$1" = "view" ]; then
  printf '%s\n' '{{"name":"typescript","version":"5.0.0","description":"TypeScript language"}}'
  exit 0
fi
if [ "$1" = "outdated" ]; then
  printf '%s\n' '{{"typescript":[{{"current":"5.0.0","wanted":"5.1.0","latest":"5.2.0"}},{{"current":"5.0.1","wanted":"5.1.0","latest":"5.2.0"}}]}}'
  exit 1
fi
if [ "$1" = "update" ]; then
  printf '%s\n' "npm $*" >> '{marker}'
  exit 0
fi
if [ "$1" = "install" ] || [ "$1" = "uninstall" ]; then
  printf '%s\n' "npm $*" >> '{marker}'
  exit 0
fi
exit 0
"#
        ),
    );
    write_executable(
        dir,
        "pnpm",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "outdated" ]; then
  printf '%s\n' '{{"typescript":{{"current":"5.0.0","latest":"5.2.0"}}}}'
  exit 1
fi
if [ "$1" = "--version" ]; then
  printf '%s\n' '9.12.0'
  exit 0
fi
printf '%s\n' "pnpm $*" >> '{marker}'
exit 0
"#
        ),
    );
    write_executable(
        dir,
        "yarn",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf '%s\n' '1.22.22'
  exit 0
fi
printf '%s\n' "yarn $*" >> '{marker}'
exit 0
"#
        ),
    );
}

fn install_fake_rust(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "cargo",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "search" ]; then
  printf '%s = "1.0.0" # Fake Rust binary crate\n' "$2"
  exit 0
fi
if [ "$1" = "install" ] && [ "$2" = "--list" ]; then
  printf '%s\n' 'ripgrep v14.1.1:' '    rg'
  exit 0
fi
if [ "$1" = "info" ]; then
  printf '%s\n' 'ripgrep # Line-oriented search tool' 'version: 14.1.1' 'repository: https://github.com/BurntSushi/ripgrep'
  exit 0
fi
if [ "$1" = "install" ] || [ "$1" = "uninstall" ] || [ "$1" = "install-update" ]; then
  printf '%s\n' "cargo $*" >> '{marker}'
  exit 0
fi
exit 0
"#
        ),
    );
    write_executable(dir, "rustc", "#!/bin/sh\nprintf '%s\\n' 'rustc 1.97.0'\n");
    write_executable(dir, "cargo-install-update", "#!/bin/sh\nexit 0\n");
}

fn install_fake_rpm_ostree(dir: &Path, marker: &Path) {
    let marker = marker.display();
    write_executable(
        dir,
        "rpm-ostree",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "status" ] && [ "$2" = "--json" ]; then
  printf '%s\n' '{{"deployments":[{{"booted":true,"requested-packages":["fish"],"requested-local-packages":[]}}]}}'
  exit 0
fi
if [ "$1" = "search" ]; then
  printf '%s\n' 'htop.x86_64 : Interactive process viewer'
  exit 0
fi
printf '%s\n' "rpm-ostree $*" >> '{marker}'
exit 0
"#
        ),
    );
}

#[test]
fn discovery_is_fresh_and_backend_can_appear_after_path_change() {
    let empty = temp_dir("empty-path");
    let first = run_allp(&empty, &["detect", "--json"]);
    assert!(first.status.success());
    let first_json: Value =
        serde_json::from_slice(&first.stdout).expect("detect JSON should parse");
    assert_eq!(first_json["schema_version"], 2);
    assert!(first_json["results"]
        .as_array()
        .expect("results should be an array")
        .iter()
        .any(|entry| entry["backend_id"] == "apt" && entry["state"] == "not_found"));

    let with_apt = temp_dir("with-apt");
    install_fake_apt(&with_apt, &with_apt.join("marker"), 0, 0);
    let second = run_allp(&with_apt, &["detect", "--json"]);
    assert!(second.status.success());
    let second_json: Value =
        serde_json::from_slice(&second.stdout).expect("detect JSON should parse");
    assert!(second_json["results"]
        .as_array()
        .expect("results should be an array")
        .iter()
        .any(|entry| entry["backend_id"] == "apt" && entry["state"] == "ready"));
}

#[test]
fn discovery_drops_backend_after_path_changes() {
    let dir = temp_dir("remove-apt");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let first = run_allp(&dir, &["detect", "--json"]);
    assert!(first.status.success());
    let first_json: Value =
        serde_json::from_slice(&first.stdout).expect("detect JSON should parse");
    assert!(first_json["results"]
        .as_array()
        .expect("results should be an array")
        .iter()
        .any(|entry| entry["backend_id"] == "apt" && entry["state"] == "ready"));

    fs::remove_file(dir.join("apt-get")).expect("fake apt-get should be removable");
    let second = run_allp(&dir, &["detect", "--json"]);
    assert!(second.status.success());
    let second_json: Value =
        serde_json::from_slice(&second.stdout).expect("detect JSON should parse");
    assert!(second_json["results"]
        .as_array()
        .expect("results should be an array")
        .iter()
        .any(|entry| entry["backend_id"] == "apt" && entry["state"] != "ready"));
}

#[test]
fn detect_normal_is_compact_and_verbose_contains_paths() {
    let dir = temp_dir("detect-output");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let normal = run_allp(&dir, &["detect", "--no-color"]);
    assert!(normal.status.success(), "stderr: {}", stderr(&normal));
    let normal_out = stdout(&normal);
    assert!(normal_out.contains("Package Managers"));
    assert!(normal_out.contains("System Package Managers"));
    assert!(!normal_out.contains("apt-get:"));

    let verbose = run_allp(&dir, &["detect", "--verbose", "--no-color"]);
    assert!(verbose.status.success(), "stderr: {}", stderr(&verbose));
    let verbose_out = stdout(&verbose);
    assert!(verbose_out.contains("Capabilities:"));
    assert!(verbose_out.contains("apt-get"));
}

#[test]
fn unusable_snap_is_not_ready_just_because_binary_exists() {
    let dir = temp_dir("bad-snap");
    write_executable(
        &dir,
        "snap",
        r#"#!/bin/sh
printf '%s\n' 'snapd unavailable' >&2
exit 1
"#,
    );

    let output = run_allp(&dir, &["detect", "--json"]);
    assert!(output.status.success());
    let json: Value = serde_json::from_slice(&output.stdout).expect("detect JSON should parse");
    assert!(json["results"]
        .as_array()
        .expect("results should be an array")
        .iter()
        .any(|entry| entry["backend_id"] == "snap" && entry["state"] != "ready"));
}

#[test]
fn discovery_does_not_validate_or_invoke_sudo() {
    let dir = temp_dir("detect-no-sudo");
    let marker = dir.join("sudo-called");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);
    install_fake_sudo_marker(&dir, &marker);

    let output = run_allp(&dir, &["detect", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(!marker.exists(), "discovery must not invoke sudo");
}

#[test]
fn expanded_backend_families_are_discovered_from_fake_path() {
    let dir = temp_dir("expanded-detect");
    let marker = dir.join("marker");
    install_fake_linux_family_commands(&dir);
    install_fake_brew(&dir);
    install_fake_python(&dir, &marker);
    install_fake_node(&dir, &marker);
    install_fake_rust(&dir, &marker);
    install_fake_rust(&dir, &marker);
    install_fake_rpm_ostree(&dir, &marker);

    let output = run_allp(&dir, &["detect", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let json: Value = serde_json::from_slice(&output.stdout).expect("detect JSON should parse");
    for backend_id in [
        "zypper",
        "apk",
        "xbps",
        "portage",
        "eopkg",
        "swupd",
        "rpm-ostree",
        "brew",
        "python",
        "node",
        "rust",
    ] {
        assert!(
            json["results"]
                .as_array()
                .expect("results should be an array")
                .iter()
                .any(|entry| entry["backend_id"] == backend_id && entry["state"] == "ready"),
            "{backend_id} should be ready in fake PATH"
        );
    }
}

#[test]
fn python_from_pipx_uses_pypi_source_with_pipx_installer() {
    let dir = temp_dir("python-pipx");
    let marker = dir.join("executed");
    install_fake_python(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "openai",
            "--from",
            "pipx",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("PyPI"));
    assert!(out.contains("pipx install openai"));
    assert!(!marker.exists(), "dry run must not execute pipx");
}

#[test]
fn node_from_pnpm_uses_npm_registry_with_pnpm_installer() {
    let dir = temp_dir("node-pnpm");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "typescript",
            "--from",
            "pnpm",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("npm registry"));
    assert!(out.contains("pnpm add --global typescript"));
    assert!(!marker.exists(), "dry run must not execute pnpm");
}

#[test]
fn rust_from_cargo_uses_crates_io_and_never_mutates_a_project_manifest() {
    let dir = temp_dir("rust-cargo");
    let marker = dir.join("executed");
    install_fake_rust(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "ripgrep",
            "--from",
            "cargo",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("crates.io"));
    assert!(out.contains("cargo install -- ripgrep"));
    assert!(!out.contains("cargo add"));
    assert!(!marker.exists(), "dry run must not execute Cargo");
}

#[test]
fn rpm_ostree_bazzite_alias_plans_transactional_host_layering() {
    let dir = temp_dir("bazzite-rpm-ostree");
    let marker = dir.join("executed");
    install_fake_rpm_ostree(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "htop",
            "--from",
            "bazzite",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("rpm-ostree install -- htop.x86_64"));
    assert!(out.contains("last resort"));
    assert!(out.contains("after reboot"));
    assert!(!marker.exists(), "dry run must not layer the package");
}

#[test]
fn homebrew_install_prefers_official_bootstrap_over_npm_name_collision() {
    let dir = temp_dir("homebrew-identity");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "Homebrew",
            "--scope",
            "all",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Homebrew official installer"));
    assert!(out.contains("Official installer"));
    assert!(out.contains("Conflicting name"));
    assert!(out.contains("not the Homebrew package manager"));
    assert!(out.contains("Bootstrap Homebrew with the official installer"));
    assert!(out.contains("curl -fsSL"));
    assert!(out.contains("/bin/bash"));
    assert!(!out.contains("npm install --global homebrew"));
    assert!(!marker.exists(), "dry run must not install npm homebrew");
}

#[test]
fn homebrew_bootstrap_is_available_without_detected_backends() {
    let dir = temp_dir("homebrew-no-backends");

    let output = run_allp(&dir, &["install", "homebrew", "--dry-run", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Homebrew official installer"));
    assert!(out.contains("Official installer"));
    assert!(out.contains("Dry run complete"));
}

#[test]
fn explicit_npm_homebrew_collision_is_labeled_and_not_confirmed_by_yes() {
    let dir = temp_dir("npm-homebrew-collision");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);

    let dry_run = run_allp(
        &dir,
        &[
            "install",
            "homebrew",
            "--from",
            "npm",
            "--dry-run",
            "--no-color",
        ],
    );
    assert!(dry_run.status.success(), "stderr: {}", stderr(&dry_run));
    let out = stdout(&dry_run);
    assert!(out.contains("Conflicting name"));
    assert!(out.contains("not the Homebrew package manager"));
    assert!(out.contains("npm install --global homebrew"));
    assert!(!marker.exists(), "dry run must not install npm homebrew");

    let real = run_allp(
        &dir,
        &[
            "install",
            "homebrew",
            "--from",
            "npm",
            "--yes",
            "--no-color",
        ],
    );
    assert_eq!(real.status.code(), Some(4));
    assert!(stderr(&real).contains("conflicts with Homebrew"));
    assert!(
        !marker.exists(),
        "--yes must not bypass conflicting-identity confirmation"
    );
}

#[test]
fn cross_ecosystem_exact_matches_require_selection() {
    let dir = temp_dir("cross-ecosystem");
    install_fake_apt(&dir, &dir.join("apt-marker"), 0, 0);
    install_fake_brew(&dir);

    let output = run_allp(
        &dir,
        &[
            "install",
            "git",
            "--dry-run",
            "--no-interactive",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(4));
    let err = stderr(&output);
    assert!(err.contains("Multiple install candidates"));
    assert!(err.contains("allp install git --from apt --dry-run"));
    assert!(err.contains("allp install git --from brew --dry-run"));
}

#[test]
fn scope_apps_searches_apps_and_tools_without_developer_ecosystems() {
    let dir = temp_dir("scope-apps");
    let marker = dir.join("marker");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_snap(&dir, &marker, 0);
    install_fake_brew(&dir);
    install_fake_python(&dir, &marker);
    install_fake_node(&dir, &marker);

    let output = run_allp(&dir, &["search", "git", "--scope", "apps", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("System Packages"));
    assert!(out.contains("Universal Applications"));
    assert!(out.contains("APT"));
    assert!(out.contains("Snap"));
    assert!(out.contains("Homebrew"));
    assert!(!out.contains("Developer Ecosystems"));
    assert!(!out.contains("PyPI"));
    assert!(!out.contains("npm registry"));
    assert!(!out.contains("crates.io"));
}

#[test]
fn scope_dev_includes_rust_and_excludes_app_sources() {
    let dir = temp_dir("scope-dev");
    let marker = dir.join("marker");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_snap(&dir, &marker, 0);
    install_fake_brew(&dir);
    install_fake_python(&dir, &marker);
    install_fake_node(&dir, &marker);
    install_fake_rust(&dir, &marker);

    let output = run_allp(&dir, &["search", "openai", "--scope", "dev", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Developer Ecosystems"));
    assert!(out.contains("Python"));
    assert!(out.contains("PyPI"));
    assert!(out.contains("Rust / Cargo"));
    assert!(out.contains("crates.io"));
    assert!(!out.contains("System Packages"));
    assert!(!out.contains("Universal Applications"));
    assert!(!out.contains("APT"));
    assert!(!out.contains("Snap"));
    assert!(!out.contains("Homebrew"));
}

#[test]
fn scope_all_uses_required_group_order() {
    let dir = temp_dir("scope-all-order");
    let marker = dir.join("marker");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_snap(&dir, &marker, 0);
    install_fake_python(&dir, &marker);

    let output = run_allp(
        &dir,
        &["search", "git", "--scope", "all", "--all", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    let system = out.find("System Packages").expect("system section");
    let universal = out
        .find("Universal Applications")
        .expect("universal section");
    let developer = out.find("Developer Ecosystems").expect("developer section");
    assert!(
        system < universal && universal < developer,
        "sections should be ordered system, universal, developer:\n{out}"
    );
}

#[test]
fn incompatible_scope_and_from_returns_clear_error() {
    let dir = temp_dir("scope-from-error");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let output = run_allp(
        &dir,
        &[
            "search",
            "git",
            "--from",
            "apt",
            "--scope",
            "dev",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(2));
    let err = stderr(&output);
    assert!(err.contains("outside --scope dev"));
    assert!(err.contains("--scope all"));
}

#[test]
fn apt_search_is_bounded_and_hides_weak_fuzzy_matches_by_default() {
    let dir = temp_dir("bounded-search");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let output = run_allp(&dir, &["search", "git", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("git"));
    assert!(out.contains("git-scm"));
    assert!(out.contains("Related"));
    assert!(!out.contains("libtest-requires-git"));
    assert!(
        out.lines().count() < 80,
        "search output was too large:\n{out}"
    );
}

#[test]
fn snap_related_matches_remain_visible() {
    let dir = temp_dir("snap-related");
    install_fake_snap(&dir, &dir.join("marker"), 0);

    let output = run_allp(&dir, &["search", "git", "--from", "snap", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("git-scm"));
    assert!(out.contains("git-cola"));
    assert!(out.contains("Related"));
}

#[test]
fn snap_search_publisher_verification_is_normalized() {
    let dir = temp_dir("snap-publisher-json");
    install_fake_snap_catalog(&dir, &dir.join("executed"));

    let output = run_allp(&dir, &["search", "pycharm", "--from", "snap", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let json: Value = serde_json::from_slice(&output.stdout).expect("search JSON should parse");
    let result = &json["results"]["candidates"][0];
    assert_eq!(result["source"], "JetBrains · Verified");
    assert_eq!(result["metadata"]["snap.publisher_name"], "JetBrains");
    assert_eq!(
        result["metadata"]["snap.publisher_verification"],
        "verified"
    );
    assert_eq!(result["metadata"]["snap.availability"], "discovered");
    assert_eq!(result["metadata"]["snap.discovery.query"], "pycharm");
}

#[test]
fn snap_discovery_rows_are_not_rendered_as_installable_exact_packages() {
    let dir = temp_dir("snap-discovery-rendering");
    install_fake_snap_catalog(&dir, &dir.join("executed"));

    let output = run_allp(&dir, &["search", "pycharm", "--from", "snap", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Exact search match"));
    assert!(out.contains("JetBrains · Verified"));
    assert!(out.contains("availability not yet verified"));
    assert!(!out.contains("Exact package name"));
}

#[test]
fn snap_classic_install_plan_uses_info_validation_and_classic_flag() {
    let dir = temp_dir("snap-classic-plan");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "pycharm",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Package: pycharm"));
    assert!(out.contains("Software: PyCharm"));
    assert!(out.contains("Publisher: JetBrains · Verified"));
    assert!(out.contains("Channel: latest/stable"));
    assert!(out.contains("Confinement: Classic"));
    assert!(out.contains("snap install pycharm --classic"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn snap_strict_install_plan_does_not_add_classic_flag() {
    let dir = temp_dir("snap-strict-plan");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "strict-app",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("snap install strict-app"));
    assert!(out.contains("Confinement: Strict"));
    assert!(!out.contains("--classic"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn snap_info_canonical_name_replaces_search_result_before_planning() {
    let dir = temp_dir("snap-canonical-plan");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "display-title",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Package: canonical-title"));
    assert!(out.contains("Software: Display Title"));
    assert!(out.contains("snap install canonical-title"));
    assert!(!out.contains("snap install display-title"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn snap_stale_search_result_is_blocked_before_install() {
    let dir = temp_dir("snap-stale-result");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "stale-snap",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(7));
    let err = stderr(&output);
    assert!(err.contains("Snap candidate unavailable"));
    assert!(err.contains("Search status: Found"));
    assert!(err.contains("Install status: Stale"));
    assert!(err.contains("Resolution command:"));
    assert!(err.contains("snap info stale-snap"));
    assert!(err.contains("Resolution exit code: 1"));
    assert!(err.contains("error: snap \"stale-snap\" not found"));
    assert!(err.contains("stale or search-only Snap Store result"));
    assert!(!err.contains("invalid input"));
    assert!(!marker.exists(), "stale result must not execute install");
}

#[test]
fn snap_unavailable_result_does_not_invoke_sudo_or_install() {
    let dir = temp_dir("snap-unavailable-no-sudo");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_snap_catalog(&dir, &marker);
    install_fake_sudo_marker(&dir, &sudo_marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "stale-snap",
            "--from",
            "snap",
            "--yes",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(7));
    assert!(stderr(&output).contains("Snap candidate unavailable"));
    assert!(
        !marker.exists(),
        "unavailable snap must not execute install"
    );
    assert!(
        !sudo_marker.exists(),
        "unavailable snap must not request sudo"
    );
}

#[test]
fn scope_input_followed_directly_by_package_input_has_no_stale_blank() {
    let dir = temp_dir("scope-package-no-stale-newline");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &["install", "pycharm", "--dry-run", "--no-color"],
        "1\n1\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = normalized_stdout(&output);
    assert!(out.contains("Choose a search scope [1-3, 0 to cancel]:"));
    assert!(out.contains("Select a package [1-1, 0 to cancel]:"));
    assert!(!out.contains("Please enter a number between 1 and 1."));
    assert!(out.contains("● Validating Snap package..."));
    assert!(out.contains("snap info pycharm"));
    assert!(out.contains("snap install pycharm --classic"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn explicit_blank_package_input_is_reported_once_before_accepting_selection() {
    let dir = temp_dir("scope-package-explicit-blank");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &["install", "pycharm", "--dry-run", "--no-color"],
        "1\n\n1\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = normalized_stdout(&output);
    assert_eq!(
        out.matches("Please enter a number between 1 and 1.")
            .count(),
        1
    );
    assert!(out.contains("snap install pycharm --classic"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn eof_during_package_selection_cancels_without_looping() {
    let dir = temp_dir("scope-package-eof");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &["install", "pycharm", "--dry-run", "--no-color"],
        "1\n",
    );

    assert_eq!(output.status.code(), Some(9));
    let combined = format!("{}{}", normalized_stdout(&output), stderr(&output));
    assert!(combined.contains("input closed before a selection was made"));
    assert!(!marker.exists(), "EOF must not execute snap install");
}

#[test]
fn snap_interactive_selection_prompts_before_validation_failure() {
    let dir = temp_dir("snap-interactive-validation");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &[
            "install",
            "stale-snap",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
        "1\n0\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = normalized_stdout(&output);
    assert!(out.contains("Select a package [1-1, 0 to cancel]:"));
    let prompt_index = out
        .find("Select a package [1-1, 0 to cancel]:")
        .expect("selection prompt should be visible");
    let validation_index = out
        .find("● Validating Snap package...")
        .expect("validation stage should be visible");
    assert!(prompt_index < validation_index);
    assert!(out[..validation_index].ends_with('\n'));
    assert!(out.contains("Command:"));
    assert!(out.contains("snap info stale-snap"));
    assert!(out.contains("✖ Snap candidate unavailable"));
    assert!(out.contains("[1] Search again"));
    assert!(out.contains("[2] Try another installer"));
    assert!(out.contains("[3] Show Snap diagnostics"));
    assert!(out.contains("[0] Cancel"));
    assert!(!out.contains("invalid input"));
    assert!(
        !marker.exists(),
        "failed validation must not execute install"
    );
}

#[test]
fn snap_single_result_prompts_and_validates_before_dry_run_plan() {
    let dir = temp_dir("snap-single-result-prompt");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &[
            "install",
            "pycharm",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
            "-v",
        ],
        "1\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = normalized_stdout(&output);
    assert!(out.contains("Select a package [1-1, 0 to cancel]:"));
    assert!(out.contains("● Validating Snap package..."));
    assert!(out.contains("snap info pycharm"));
    assert!(out.contains("\"info\", \"pycharm\""));
    assert!(out.contains("snap install pycharm --classic"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn snap_validation_actions_support_retry_diagnostics_and_cancel() {
    let dir = temp_dir("snap-validation-actions");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let diagnostics = run_allp_pty(
        &dir,
        &[
            "install",
            "stale-snap",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
        "1\n3\n0\n",
    );
    assert!(
        diagnostics.status.success(),
        "stderr: {}",
        stderr(&diagnostics)
    );
    let out = normalized_stdout(&diagnostics);
    assert!(out.contains("error: snap \"stale-snap\" not found"));
    assert!(out.contains("Snap diagnostics"));
    assert!(out.contains("Executable:"));
    assert!(out.contains("Discovery command:"));
    assert!(out.contains("Discovery exit code:"));
    assert!(out.contains("Discovery stdout:"));
    assert!(out.contains("Discovery stderr:"));
    assert!(out.contains("Exact resolution command:"));
    assert!(out.contains("Resolution exit code:"));
    assert!(out.contains("Resolution stdout:"));
    assert!(out.contains("Resolution stderr:"));
    assert!(out.contains("Candidate state:"));
    assert!(out.contains("[1] Retry validation"));
    assert!(out.contains("[2] Search again"));
    assert!(out.contains("[3] Try another installer"));

    let retry = run_allp_pty(
        &dir,
        &[
            "install",
            "stale-snap",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
        "1\n1\n1\n0\n",
    );
    assert!(retry.status.success(), "stderr: {}", stderr(&retry));
    let retry_out = normalized_stdout(&retry);
    assert!(
        retry_out
            .matches("Select a package [1-1, 0 to cancel]:")
            .count()
            >= 2
    );
    assert!(
        !marker.exists(),
        "validation actions must not execute install"
    );
}

#[test]
fn snap_try_another_installer_searches_other_backends_without_silent_selection() {
    let dir = temp_dir("snap-try-another-installer");
    let snap_marker = dir.join("snap-install");
    let flatpak_marker = dir.join("flatpak-commands");
    install_fake_snap_catalog(&dir, &snap_marker);
    install_fake_flatpak_with_marker(&dir, &flatpak_marker);
    install_fake_rust(&dir, &dir.join("cargo-commands"));

    let output = run_allp_pty(
        &dir,
        &[
            "install",
            "telegram",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
        "1\n2\n0\n",
    );

    let out = normalized_stdout(&output);
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdout: {out}\nstderr: {}",
        stderr(&output)
    );
    assert!(out.contains("[2] Try another installer"));
    assert!(out.contains("org.telegram.desktop"));
    assert!(out.contains("Select a package"));
    assert!(
        !snap_marker.exists(),
        "Try another installer must not execute Snap install"
    );
    let flatpak_commands =
        fs::read_to_string(flatpak_marker).expect("flatpak search should be attempted");
    assert!(flatpak_commands.contains("search telegram"));
}

#[test]
fn snap_validation_success_with_warning_stderr_continues_in_verbose_mode() {
    let dir = temp_dir("snap-warning-stderr-success");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "warn-stderr",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
            "-v",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Snap warning:"));
    assert!(out.contains("warning: using cached Snap metadata"));
    assert!(out.contains("snap install warn-stderr"));
    assert!(!marker.exists(), "dry run must not execute snap install");
}

#[test]
fn snap_validation_failure_reports_stderr_stdout_signal_and_parse_errors() {
    let dir = temp_dir("snap-native-failure-detail");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let stderr_failure = run_allp(
        &dir,
        &[
            "install",
            "fail-stderr",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );
    assert_eq!(stderr_failure.status.code(), Some(7));
    let err = stderr(&stderr_failure);
    assert!(err.contains("Snap candidate unavailable"));
    assert!(err.contains("Resolution command:"));
    assert!(err.contains("snap info fail-stderr"));
    assert!(err.contains("Resolution exit code: 2"));
    assert!(err.contains("native stderr validation failure"));

    let stdout_failure = run_allp(
        &dir,
        &[
            "install",
            "fail-stdout",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );
    assert_eq!(stdout_failure.status.code(), Some(7));
    let err = stderr(&stdout_failure);
    assert!(err.contains("Snap candidate unavailable"));
    assert!(err.contains("Resolution exit code: 3"));
    assert!(err.contains("native stdout validation failure"));

    let signal_failure = run_allp(
        &dir,
        &[
            "install",
            "signal-kill",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );
    assert_eq!(signal_failure.status.code(), Some(7));
    let err = stderr(&signal_failure);
    assert!(err.contains("Snap candidate unavailable"));
    assert!(err.contains("Resolution exit code: unavailable"));
    assert!(err.contains("terminated by signal"));

    let parse_failure = run_allp(
        &dir,
        &[
            "install",
            "parse-bad",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );
    assert_eq!(parse_failure.status.code(), Some(10));
    let err = stderr(&parse_failure);
    assert!(err.contains("Snap metadata parsing failed"));
    assert!(err.contains("Raw stdout:"));
    assert!(err.contains("this is not snap metadata"));
    assert!(!err.contains("Snap validation failed"));

    assert!(
        !marker.exists(),
        "failed validation must not execute install"
    );
}

#[test]
fn snap_diagnostics_include_command_exit_code_stdout_and_stderr() {
    let dir = temp_dir("snap-diagnostics-detail");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &[
            "install",
            "fail-stderr",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
        "1\n3\n0\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = normalized_stdout(&output);
    assert!(out.contains("Snap diagnostics"));
    assert!(out.contains("Executable:"));
    assert!(out.contains("Discovery command:"));
    assert!(out.contains("Exact resolution command:"));
    assert!(out.contains("snap info fail-stderr"));
    assert!(out.contains("Resolution exit code:"));
    assert!(out.contains("2"));
    assert!(out.contains("Resolution stdout:"));
    assert!(out.contains("<empty>"));
    assert!(out.contains("Resolution stderr:"));
    assert!(out.contains("native stderr validation failure"));
    assert!(out.contains("Candidate state:"));
    assert!(out.contains("[1] Retry validation"));
    assert!(out.contains("[2] Search again"));
    assert!(out.contains("[3] Try another installer"));
    assert!(out.contains("[0] Cancel"));
    assert!(!marker.exists(), "diagnostics must not execute install");
}

#[test]
fn snap_search_again_reruns_backend_and_does_not_reuse_cached_results() {
    let dir = temp_dir("snap-search-again-reruns");
    let marker = dir.join("snap-search-count");
    install_fake_snap_retry_search(&dir, &marker);

    let output = run_allp_pty(
        &dir,
        &[
            "install",
            "pycharm",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
        "1\n1\n1\n0\n",
    );

    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        normalized_stdout(&output),
        stderr(&output)
    );
    let out = normalized_stdout(&output);
    assert!(out.contains("pycharm-fresh"), "{out}");
    assert_eq!(
        out.matches("Select a package [1-1, 0 to cancel]:").count(),
        2
    );
    let searches = fs::read_to_string(marker).expect("search counter should be written");
    assert_eq!(searches.lines().count(), 2);
}

#[test]
fn snap_edge_only_package_requires_explicit_channel_choice() {
    let dir = temp_dir("snap-edge-only");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "edge-only",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(4));
    let err = stderr(&output);
    assert!(err.contains("no stable channel"));
    assert!(err.contains("will not silently choose"));
    assert!(
        !marker.exists(),
        "edge-only package must not execute install"
    );
}

#[test]
fn snap_multiple_stable_tracks_require_selection() {
    let dir = temp_dir("snap-multi-stable");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "multi-stable",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(4));
    assert!(stderr(&output).contains("multiple stable tracks"));
    assert!(
        !marker.exists(),
        "ambiguous channel must not execute install"
    );
}

#[test]
fn snap_unsupported_architecture_blocks_install() {
    let dir = temp_dir("snap-wrong-arch");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "wrong-arch",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(7));
    assert!(stderr(&output).contains("not available for architecture"));
    assert!(
        !marker.exists(),
        "unsupported architecture must not execute install"
    );
}

#[test]
fn snap_already_installed_does_not_plan_normal_install() {
    let dir = temp_dir("snap-already-installed");
    let marker = dir.join("executed");
    install_fake_snap_catalog(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "installed-app",
            "--from",
            "snap",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("installed-app is already installed"));
    assert!(out.contains("Installed version: 1.0 (latest/beta)"));
    assert!(!out.contains("snap install installed-app"));
    assert!(
        !marker.exists(),
        "already installed package must not execute"
    );
}

#[test]
fn snap_real_execution_uses_central_sudo_and_classic_plan() {
    let dir = temp_dir("snap-real-classic");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_snap_catalog(&dir, &marker);
    install_fake_sudo_marker(&dir, &sudo_marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "pycharm",
            "--from",
            "snap",
            "--yes",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let executed = fs::read_to_string(&marker).expect("fake snap install should execute");
    assert!(executed.contains("install pycharm --classic"));
    assert!(
        sudo_marker.exists(),
        "root-required snap install should use sudo"
    );
    assert!(!stdout(&output).contains("sudo -- sudo"));
    assert!(!stderr(&output).contains("sudo -- sudo"));
}

#[test]
fn small_search_limit_preserves_backend_diversity() {
    let dir = temp_dir("diverse-search");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);
    install_fake_snap(&dir, &dir.join("marker"), 0);

    let output = run_allp(&dir, &["search", "git", "--limit", "5", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("APT"));
    assert!(out.contains("Snap"));
    assert!(out.contains("git-scm"));
}

#[test]
fn exact_search_hides_related_matches() {
    let dir = temp_dir("exact-search");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let output = run_allp(&dir, &["search", "git", "--exact", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("git"));
    assert!(!out.contains("git-scm"));
}

#[test]
fn install_from_backend_dry_run_constructs_plan_without_executing() {
    let dir = temp_dir("install-dry-run");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(
        &dir,
        &["install", "git", "--from", "apt", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Action: Install system package"));
    assert!(out.contains("Command:"));
    assert!(out.contains("Privilege: Administrator access required"));
    assert!(out.contains("install -- git"));
    assert!(!marker.exists(), "dry run must not execute apt-get");
}

#[test]
fn apt_install_already_installed_does_not_plan_reinstall() {
    let dir = temp_dir("apt-already-installed");
    let marker = dir.join("executed");
    install_fake_apt_installed(&dir, &marker);

    let output = run_allp(
        &dir,
        &["install", "git", "--from", "apt", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("git is already installed"));
    assert!(out.contains("Installed version: 1.0"));
    assert!(out.contains("Nothing to install."));
    assert!(!out.contains("Install system package"));
    assert!(
        !marker.exists(),
        "already installed package must not run apt"
    );
}

#[test]
fn apt_lock_contention_is_busy_not_generic_exit_failure() {
    let dir = temp_dir("apt-busy");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_apt_busy(&dir, &marker);
    install_fake_sudo_marker(&dir, &sudo_marker);

    let output = run_allp(
        &dir,
        &["install", "git", "--from", "apt", "--yes", "--no-color"],
    );

    assert_eq!(output.status.code(), Some(11));
    let err = stderr(&output);
    assert!(err.contains("APT is busy"));
    assert!(err.contains("/var/lib/dpkg/lock-frontend"));
    assert!(err.contains("packagekitd"));
    assert!(err.contains("PID: 7515"));
    assert!(err.contains("Do not remove the lock file"));
    assert!(!err.contains("APT command failed with exit code 100"));
}

#[test]
fn non_interactive_install_ambiguity_explains_recovery() {
    let dir = temp_dir("install-ambiguity");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);
    install_fake_snap(&dir, &dir.join("marker"), 0);

    let output = run_allp(&dir, &["install", "git", "--dry-run", "--no-color"]);

    assert_eq!(output.status.code(), Some(4));
    let err = stderr(&output);
    assert!(err.contains("Multiple install candidates"));
    assert!(err.contains("allp install git --from apt --dry-run"));
    assert!(err.contains("allp install git-scm --from snap --dry-run"));
}

#[test]
fn non_interactive_install_requires_an_exact_match_even_for_one_result() {
    let dir = temp_dir("install-related-only");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    write_executable(
        &dir,
        "apt-cache",
        "#!/bin/sh\nprintf '%s\\n' 'git-cola - graphical git client'\n",
    );

    let output = run_allp(&dir, &["install", "git", "--from", "apt", "--yes"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(stderr(&output).contains("exact match"));
    assert!(!marker.exists());
}

#[test]
fn remove_reports_a_failed_inventory_before_selecting_a_package() {
    let dir = temp_dir("remove-incomplete-inventory");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    write_executable(
        &dir,
        "dpkg-query",
        "#!/bin/sh\necho 'inventory unavailable' >&2\nexit 1\n",
    );

    let output = run_allp(&dir, &["remove", "git", "--from", "apt", "--yes"]);
    assert_eq!(output.status.code(), Some(8));
    assert!(stderr(&output).contains("inventory unavailable"));
    assert!(!marker.exists());
}

#[test]
fn remove_ownership_ambiguity_uses_installed_inventories() {
    let dir = temp_dir("remove-ownership");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);
    install_fake_flatpak(&dir);

    let output = run_allp(&dir, &["remove", "code", "--dry-run", "--no-color"]);

    assert_eq!(output.status.code(), Some(4));
    let err = stderr(&output);
    assert!(err.contains("Multiple installed copies"));
    assert!(err.contains("allp remove code --from apt"));
    assert!(err.contains("allp remove com.visualstudio.Code --from flatpak"));
}

#[test]
fn update_dry_run_json_is_clean_and_executes_zero_commands() {
    let dir = temp_dir("update-dry-run-json");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(&dir, &["update", "--from", "apt", "--dry-run", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stderr(&output).is_empty());
    assert!(!marker.exists(), "dry run must not execute native command");
    let json: Value = serde_json::from_slice(&output.stdout).expect("update JSON should parse");
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["command"], "update");
    assert_eq!(json["results"][0]["status"], "dry_run");
}

#[test]
fn self_update_offline_check_is_structured_and_persists_no_credentials() {
    let dir = temp_dir("self-update-offline");
    let output = run_allp(
        &dir,
        &["self-update", "--offline", "--check-only", "--json"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let json: Value =
        serde_json::from_slice(&output.stdout).expect("self-update JSON should parse");
    assert_eq!(json["status"], "offline");
    let state_path = dir.join("xdg-state/allp/self-update.json");
    let state = fs::read_to_string(state_path).expect("self-update state should be persisted");
    assert!(state.contains("update_channel"));
    assert!(!state.to_ascii_lowercase().contains("token"));
    assert!(!state.to_ascii_lowercase().contains("credential"));
}

#[test]
fn update_skip_self_update_does_not_create_self_update_state() {
    let dir = temp_dir("update-skip-self");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "apt",
            "--skip-self-update",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("skipped by --skip-self-update"));
    assert!(!dir.join("xdg-state/allp/self-update.json").exists());
    assert!(!marker.exists());
}

#[test]
fn update_self_only_offline_stops_before_backend_updates() {
    let dir = temp_dir("update-self-only");
    let marker = dir.join("executed");
    let discovery_marker = dir.join("discovery-executed");
    install_fake_apt(&dir, &marker, 0, 0);
    write_executable(
        &dir,
        "brew",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nif [ \"$1\" = \"--version\" ]; then printf '%s\\n' 'Homebrew 6.0.15'; exit 0; fi\nif [ \"$1\" = \"--prefix\" ]; then printf '%s\\n' '{}'; exit 0; fi\nexit 0\n",
            discovery_marker.display(),
            dir.display()
        ),
    );
    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "apt",
            "--self-only",
            "--offline",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("offline mode"));
    assert!(!marker.exists(), "--self-only must not update backends");
    assert!(
        !discovery_marker.exists(),
        "phase 1 --self-only must finish before Homebrew/backend discovery"
    );
}

#[test]
fn completed_self_update_guard_skips_second_check_and_continues_update() {
    let dir = temp_dir("update-reexecution-guard");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    let output = run_allp_in_with_env(
        &dir,
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["update", "--from", "apt", "--dry-run", "--no-color"],
        &[("ALLP_SELF_UPDATE_COMPLETED", Path::new("1"))],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("already completed in this process chain"));
    assert!(out.contains("Refresh package metadata"));
    assert!(!marker.exists());
}

#[test]
fn completed_standalone_self_update_guard_does_not_reenter_update_check() {
    let dir = temp_dir("self-update-reexecution-guard");
    let output = run_allp_in_with_env(
        &dir,
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["self-update", "--no-color"],
        &[
            ("ALLP_SELF_UPDATE_COMPLETED", Path::new("1")),
            (
                "ALLP_SELF_UPDATE_VERSION",
                Path::new(allp::build_identity::DISPLAY_VERSION),
            ),
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("completed in this process chain"));
    let state = fs::read_to_string(dir.join("xdg-state/allp/self-update.json"))
        .expect("deferred completion should update state");
    assert!(state.contains(&format!(
        "\"last_successful_version\": \"{}\"",
        allp::build_identity::BASE_VERSION
    )));
    assert!(state.contains("\"last_successful_build\""));
}

#[test]
fn self_update_network_failure_can_continue_backend_dry_run() {
    let dir = temp_dir("update-network-failure");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    write_executable(
        &dir,
        "curl",
        "#!/bin/sh\nprintf '%s\\n' 'network unavailable' >&2\nexit 7\n",
    );
    let output = run_allp_with_live_self_update(
        &dir,
        &["update", "--from", "apt", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(stderr(&output).contains("Allp self-update check failed"));
    assert!(out.contains("Refresh package metadata"));
    assert!(!marker.exists());
}

#[test]
fn self_only_network_failure_does_not_run_backends() {
    let dir = temp_dir("self-only-network-failure");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    write_executable(
        &dir,
        "curl",
        "#!/bin/sh\nprintf '%s\\n' 'network unavailable' >&2\nexit 7\n",
    );
    let output = run_allp_with_live_self_update(
        &dir,
        &["update", "--from", "apt", "--self-only", "--no-color"],
    );

    assert!(!output.status.success());
    assert!(stderr(&output).contains("network unavailable"));
    assert!(!marker.exists(), "failed --self-only must not run backends");
}

#[test]
fn update_dry_run_shows_detected_and_selected_sets() {
    let dir = temp_dir("update-selected");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_snap(&dir, &marker, 0);

    let output = run_allp(
        &dir,
        &["update", "--from", "apt", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(!marker.exists(), "dry run must not execute native command");
    let out = stdout(&output);
    assert!(out.contains("Environment Scan"));
    assert!(out.contains("Detected tools: APT, Snap"));
    assert!(out.contains("Selected for execution: APT"));
    assert!(out.contains("Planned Operation"));
    assert!(out.contains("Privilege: Administrator access required"));
    assert!(out.contains("0 commands executed"));
}

#[test]
fn apt_upgrade_parses_updated_and_phased_deferred_results() {
    let dir = temp_dir("apt-phased-upgrade");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_sudo_marker(&dir, &sudo_marker);
    install_fake_apt_phased_upgrade(&dir, &marker);

    let output = run_allp(&dir, &["upgrade", "--from", "apt", "--yes", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Updated · 1 package"));
    assert!(out.contains("Deferred · 3 phased updates"));
    assert!(!out.contains("Failed"));
    let executed = fs::read_to_string(&marker).expect("fake apt upgrade should execute");
    assert!(executed.contains("apt-upgrade"));
}

#[test]
fn apt_upgrade_installs_required_new_dependencies_without_full_upgrade() {
    let dir = temp_dir("apt-required-new-dependencies");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt(&dir, &marker, 0, 0);
    write_executable(
        &dir,
        "apt-get",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "-o" ]; then shift 2; fi
if [ "$1" = "update" ]; then exit 0; fi
if [ "$*" != "upgrade --with-new-pkgs -y" ]; then
  printf '%s\n' "unexpected or unsafe upgrade args: $*" >&2
  exit 100
fi
printf '%s\n' "$*" >> '{}'
printf '%s\n' '1 upgraded, 3 newly installed, 0 to remove and 0 not upgraded.'
"#,
            marker.display()
        ),
    );
    let output = run_allp(&dir, &["upgrade", "--from", "apt", "--yes", "--no-color"]);
    assert!(
        output.status.success(),
        "{} {}",
        stdout(&output),
        stderr(&output)
    );
    assert!(stdout(&output).contains("Updated · 4 packages"));
    assert!(!stdout(&output).contains("Deferred"));
    assert!(fs::read_to_string(marker)
        .expect("native invocation")
        .contains("upgrade --with-new-pkgs -y"));
}

#[test]
fn apt_metadata_refresh_omits_yes_while_follow_up_upgrade_includes_it() {
    let dir = temp_dir("apt-update-without-yes");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_phased_upgrade(&dir, &marker);

    let output = run_allp(&dir, &["upgrade", "--from", "apt", "--yes", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let executed = fs::read_to_string(marker).expect("APT operations should execute");
    assert!(
        executed
            .lines()
            .any(|line| line == "apt-update args=update -o APT::Update::Error-Mode=any"),
        "apt-get update must never receive the noninteractive -y flag: {executed}"
    );
    assert!(
        executed
            .lines()
            .any(|line| line == "apt-upgrade args=upgrade --with-new-pkgs -y"),
        "the actual apt-get upgrade should receive -y after ALLP confirmation: {executed}"
    );
}

#[test]
fn interactive_apt_upgrade_confirmation_adds_native_yes_before_tui_execution() {
    let dir = temp_dir("apt-interactive-confirmation");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_phased_upgrade(&dir, &marker);

    // Prime the metadata timestamp so the next invocation matches the direct
    // APT-upgrade path a user sees after a recent `allp update`.
    let refresh = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "apt",
            "--yes",
            "--skip-self-update",
            "--no-color",
        ],
    );
    assert!(refresh.status.success(), "stderr: {}", stderr(&refresh));
    fs::remove_file(&marker).expect("refresh marker should be removable");

    let output = run_allp_pty_with_tui(&dir, &["upgrade", "--from", "apt", "--no-color"], "y\n");

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let executed = fs::read_to_string(marker).expect("APT upgrade should execute");
    assert_eq!(
        executed.trim(),
        "apt-upgrade args=upgrade --with-new-pkgs -y"
    );
    let rendered = normalized_stdout(&output);
    assert!(
        rendered.contains("upgrade --with-new-pkgs -y"),
        "the reviewed plan must show the exact noninteractive command: {rendered}"
    );
}

#[test]
fn maintenance_tui_exposes_native_prompt_without_newline_and_keeps_child_foreground() {
    let dir = temp_dir("native-prompt-visible");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    write_executable(
        &dir,
        "snap",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "version" ]; then
  printf '%s\n' 'snap 2.0' 'snapd 2.0'
  exit 0
fi
if [ "$1" = "refresh" ]; then
  printf 'NATIVE_REFRESH_PROMPT [y/N]: '
  read answer
  printf '%s\n' "$answer" > '{}'
  [ "$answer" = "y" ]
  exit
fi
exit 0
"#,
            marker.display()
        ),
    );

    let output = run_allp_pty_with_tui_after_prompt(
        &dir,
        &["upgrade", "--from", "snap", "--yes", "--no-color"],
        "NATIVE_REFRESH_PROMPT [y/N]:",
        "y\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        fs::read_to_string(marker)
            .expect("native prompt answer should be recorded")
            .trim(),
        "y"
    );
    let rendered = stdout(&output);
    assert!(
        rendered.contains("NATIVE_REFRESH_PROMPT [y/N]:"),
        "a newline-less native prompt must remain visible: {rendered}"
    );
}

#[test]
fn apt_upgrade_is_deferred_when_required_metadata_refresh_fails() {
    let dir = temp_dir("apt-refresh-dependency");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_failed_refresh(&dir, &marker);

    let output = run_allp(&dir, &["upgrade", "--from", "apt", "--yes", "--no-color"]);

    assert_eq!(output.status.code(), Some(8));
    assert!(stdout(&output).contains("Deferred"));
    assert!(stdout(&output).contains("required metadata refresh failed"));
    let executed = fs::read_to_string(marker).expect("refresh should execute");
    assert!(executed.contains("apt-update"));
    assert!(!executed.contains("apt-upgrade"));
}

#[test]
fn apt_stale_metadata_override_runs_upgrade_with_native_yes_flag() {
    let dir = temp_dir("apt-stale-override");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_failed_refresh(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "upgrade",
            "--from",
            "apt",
            "--allow-stale-metadata",
            "--yes",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(8));
    let executed = fs::read_to_string(marker).expect("refresh and upgrade should execute");
    assert!(executed.contains("apt-update"));
    assert!(executed.contains("apt-upgrade upgrade --with-new-pkgs -y"));
}

#[test]
fn maintenance_tui_streams_native_output_with_only_apt_style_progress_in_a_pty() {
    let dir = temp_dir("maintenance-tui");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_phased_upgrade(&dir, &marker);

    let output = run_allp_pty_with_tui(
        &dir,
        &["update", "--from", "apt", "--yes", "--skip-self-update"],
        "",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    assert!(rendered.contains("Progress: ["));
    assert!(!rendered.contains("ALLP · UPDATE · LIVE"));
    assert!(!rendered.contains("RUNNING ·"));
    assert!(rendered.contains("apt update native output"));
    assert!(!rendered.contains("› apt update native output"));
    assert!(rendered.contains("Update Summary"));
}

#[test]
fn maintenance_tui_reports_the_current_snap_downloads() {
    check_snap_progress(false, false);
}

#[test]
fn maintenance_tui_recovers_snap_progress_after_a_temporary_api_failure() {
    check_snap_progress(false, true);
}

#[test]
fn maintenance_tui_shows_system_snap_activity_when_initial_snapshot_fails() {
    check_snap_progress(true, false);
}

fn check_snap_progress(initial_failure: bool, polling_failure: bool) {
    let dir = temp_dir("snap-tui");
    let refresh_started = dir.join("refresh-started");
    let progress_delivered = dir.join("progress-delivered");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    write_executable(
        &dir,
        "snap",
        &format!(
            r#"#!/bin/sh
case "$1" in
  version) printf 'snap 2.75\nsnapd 2.75\n' ;;
  refresh)
    : > '{}'
    remaining=15
    while [ "$remaining" -gt 0 ]; do
      if [ -f '{}' ]; then
        /bin/sleep 1.5
        printf '%s\n' 'firefox 160.0 refreshed' 'brave 1.99 refreshed'
        exit 0
      fi
      /bin/sleep 1
      remaining=$((remaining - 1))
    done
    exit 1 ;;
esac
"#,
            refresh_started.display(),
            progress_delivered.display(),
        ),
    );
    let socket = dir.join("missing-snapd.socket");
    let listener = match UnixListener::bind(&socket) {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            eprintln!("skipping Snap progress test: Unix socket unavailable: {error}");
            return;
        }
        Err(error) => panic!("fake snapd socket: {error}"),
    };
    listener.set_nonblocking(true).unwrap();
    let (stop, stopped) = mpsc::channel();
    let server = thread::spawn(move || {
        let mut samples = 0;
        while stopped.try_recv() == Err(mpsc::TryRecvError::Empty) {
            let (mut stream, _) = match listener.accept() {
                Ok(connection) => connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(error) => panic!("fake snapd accept failed: {error}"),
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut lines = BufReader::new(&stream).lines();
            let request = lines.next().unwrap().unwrap();
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            if request.contains(" /v2/changes?") {
                if initial_failure && !refresh_started.is_file() {
                    write!(stream, "HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n{{\"type\":\"error\",\"status-code\":503,\"result\":{{\"message\":\"temporarily unavailable\"}}}}").unwrap();
                    continue;
                }
                if polling_failure && refresh_started.is_file() && samples == 1 {
                    samples += 1;
                    write!(stream, "HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n{{\"type\":\"error\",\"status-code\":503,\"result\":{{\"message\":\"temporarily unavailable\"}}}}").unwrap();
                    continue;
                }
            }
            let download = |name: &str, status: &str, done: u64| {
                serde_json::json!({
                    "kind": "download-snap", "status": status,
                    "summary": format!("Download snap \"{name}\""),
                    "progress": { "done": done, "total": 100 }
                })
            };
            let change = |id: &str, tasks: Vec<Value>| serde_json::json!({ "id": id, "kind": "refresh-snap", "ready": false, "tasks": tasks });
            let mut changes = if initial_failure {
                Vec::new()
            } else {
                vec![change("319", vec![download("unrelated", "Doing", 99)])]
            };
            if request.contains(" /v2/changes?") && refresh_started.is_file() {
                samples += 1;
                let tasks = match samples {
                    1 => vec![
                        download("firefox", "Doing", 25),
                        download("brave", "Doing", 97),
                    ],
                    n if n == 2 || polling_failure && n == 3 => vec![
                        download("firefox", "Doing", 55),
                        download("brave", "Done", 100),
                    ],
                    _ => vec![serde_json::json!({
                        "kind": "mount-snap", "status": "Doing", "summary": "Mount snap firefox", "data": {"affected-snaps": ["firefox"]}
                    })],
                };
                changes.push(change("320", tasks));
            }
            let body = serde_json::json!({ "type": "sync", "status-code": 200, "result": changes });
            write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}").unwrap();
            if samples >= (if polling_failure { 4 } else { 3 }) {
                fs::write(&progress_delivered, "").unwrap();
            }
        }
    });
    let output = run_allp_pty_with_tui(&dir, &["upgrade", "--from", "snap", "--yes"], "");
    let _ = stop.send(());
    server.join().expect("fake snapd should finish");
    fs::remove_file(socket).expect("remove fake snapd socket");

    let rendered = stdout(&output);
    assert!(output.status.success(), "{rendered}");
    assert!(rendered.contains("Downloading firefox 25%"), "{rendered}");
    if !initial_failure {
        assert!(
            rendered.contains("Downloading firefox 25%, brave 97%"),
            "{rendered}"
        );
    }
    assert!(rendered.contains("Downloading firefox 55%"), "{rendered}");
    assert!(rendered.contains("firefox · Mount snap"), "{rendered}");
    if initial_failure {
        assert!(rendered.contains("System activity:"), "{rendered}");
    } else {
        assert!(!rendered.contains("Downloading unrelated"), "{rendered}");
    }
    if polling_failure {
        assert!(rendered.contains("retrying"), "{rendered}");
    }
    assert!(rendered.contains("Upgrade Summary"), "{rendered}");
}

#[test]
fn maintenance_tui_sudo_preflight_owns_a_normal_tty_before_live_rendering() {
    let dir = temp_dir("maintenance-tui-sudo-preflight-tty");
    let marker = dir.join("executed");
    let trace = dir.join("sudo-trace");
    let tty_trace = dir.join("sudo-tty-mode");
    install_fake_apt_phased_upgrade(&dir, &marker);
    install_fake_sudo_password_prompt(&dir, &trace, &tty_trace);

    let output = run_allp_pty_with_tui_after_prompt(
        &dir,
        &[
            "update",
            "--from",
            "apt",
            "--yes",
            "--skip-self-update",
            "--no-color",
        ],
        "ALLP_TEST_SUDO_PASSWORD_PROMPT",
        "correct-horse-battery-staple\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    let prompt = rendered
        .find("ALLP_TEST_SUDO_PASSWORD_PROMPT")
        .expect("the fake sudo password prompt should be rendered");
    let progress = rendered
        .find("Progress: [")
        .expect("the progress line should render after sudo preflight");
    assert!(
        prompt < progress,
        "the password prompt must occur before progress rendering starts: {rendered}"
    );
    assert!(
        !rendered[progress..].contains("ALLP_TEST_SUDO_PASSWORD_PROMPT"),
        "no interactive sudo prompt may appear inside live progress: {rendered}"
    );
    assert!(
        !rendered.contains("ALLP_TEST_UNEXPECTED_INTERACTIVE_CHILD_PROMPT"),
        "privileged children must not be allowed to open their own password prompt"
    );

    let trace = fs::read_to_string(trace).expect("sudo calls should be traced");
    let invocations = trace
        .lines()
        .filter(|line| line.starts_with("argv:"))
        .collect::<Vec<_>>();
    assert_eq!(
        invocations.first().copied(),
        Some("argv:-v"),
        "the first sudo call must be the interactive preflight"
    );
    assert_eq!(
        invocations
            .iter()
            .filter(|invocation| **invocation == "argv:-v")
            .count(),
        1,
        "a healthy one-backend run must authenticate exactly once"
    );
    assert!(
        invocations.contains(&"argv:-n -v"),
        "the preflighted credential must be checked noninteractively before the child"
    );
    assert!(
        invocations
            .iter()
            .any(|invocation| invocation.starts_with("argv:-n -- ")),
        "the root-required child must use sudo -n --"
    );
    assert!(
        !invocations
            .iter()
            .any(|invocation| invocation.starts_with("argv:-- ")),
        "a root-required child must never bypass the noninteractive sudo wrapper"
    );
    assert!(
        trace.contains("interactive-stdio-is-a-tty") && trace.contains("password-read-from-tty"),
        "sudo -v must read its password from the controlling terminal: {trace}"
    );

    let tty_mode = fs::read_to_string(tty_trace).expect("sudo should capture terminal mode");
    let flags = tty_mode
        .split(|character: char| character.is_whitespace() || character == ';')
        .collect::<Vec<_>>();
    assert!(
        flags.contains(&"icanon"),
        "sudo preflight must see canonical TTY mode: {tty_mode}"
    );
    assert!(
        flags.contains(&"echo"),
        "sudo preflight must see echo enabled: {tty_mode}"
    );
    assert!(
        !flags.contains(&"-icanon") && !flags.contains(&"-echo"),
        "the live TUI must not put the terminal in raw/no-echo mode before sudo -v: {tty_mode}"
    );
}

#[test]
fn maintenance_tui_reuses_one_preflight_for_apt_and_snap_and_wraps_every_child_in_sudo_n() {
    let dir = temp_dir("maintenance-tui-sudo-multi-backend");
    let apt_marker = dir.join("apt-executed");
    let snap_marker = dir.join("snap-executed");
    let trace = dir.join("sudo-trace");
    install_fake_apt_phased_upgrade(&dir, &apt_marker);
    install_fake_snap(&dir, &snap_marker, 0);
    install_fake_sudo_trace(&dir, &trace, 0);

    let output = run_allp_pty_with_tui(&dir, &["upgrade", "--yes", "--no-color"], "");

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let invocations = fs::read_to_string(&trace)
        .expect("sudo calls should be traced")
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(
        invocations.first().map(String::as_str),
        Some("-v"),
        "the selected root backends share one interactive sudo -v preflight"
    );
    assert_eq!(
        invocations
            .iter()
            .filter(|invocation| invocation.as_str() == "-v")
            .count(),
        1,
        "APT and Snap must not each prompt separately"
    );
    assert!(
        invocations
            .iter()
            .filter(|invocation| invocation.as_str() == "-n -v")
            .count()
            >= 2,
        "each root plan should validate the shared sudo credential noninteractively"
    );
    let children = invocations
        .iter()
        .filter(|invocation| invocation.starts_with("-n -- "))
        .collect::<Vec<_>>();
    assert!(
        children.iter().any(|child| child.contains("apt-get")),
        "APT must execute through sudo -n --: {invocations:?}"
    );
    assert!(
        children.iter().any(|child| child.contains("snap refresh")),
        "Snap must execute through sudo -n --: {invocations:?}"
    );
    assert!(
        !invocations
            .iter()
            .any(|invocation| invocation.starts_with("-- ")),
        "no privileged child may be launched through interactive sudo: {invocations:?}"
    );

    let apt_runs = fs::read_to_string(apt_marker)
        .expect("APT metadata refresh and follow-up upgrade should run")
        .lines()
        .count();
    let snap_runs = fs::read_to_string(snap_marker)
        .expect("Snap refresh should run")
        .lines()
        .count();
    assert_eq!(
        children.len(),
        apt_runs + snap_runs,
        "every native APT/Snap process must have a matching sudo -n -- invocation"
    );
}

#[test]
fn mixed_maintenance_keeps_homebrew_in_current_user_context() {
    let dir = temp_dir("maintenance-tui-apt-homebrew-privilege-boundary");
    let apt_marker = dir.join("apt-executed");
    let brew_marker = dir.join("brew-executed");
    let trace = dir.join("sudo-trace");
    install_fake_apt_phased_upgrade(&dir, &apt_marker);
    install_fake_homebrew(
        &dir,
        &brew_marker,
        true,
        0,
        r#"{"formulae":[],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );
    install_fake_sudo_trace(&dir, &trace, 0);

    let output = run_allp_pty_with_tui(
        &dir,
        &["update", "--yes", "--skip-self-update", "--no-color"],
        "",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let sudo = fs::read_to_string(trace).expect("sudo calls should be traced");
    assert_eq!(
        sudo.lines().filter(|line| *line == "-v").count(),
        1,
        "only APT should require the maintenance sudo preflight: {sudo}"
    );
    assert!(
        sudo.lines()
            .any(|line| line.starts_with("-n -- ") && line.contains("apt-get")),
        "APT must remain behind sudo -n: {sudo}"
    );
    assert!(
        sudo.lines()
            .filter(|line| line.starts_with("-n -- "))
            .all(|line| line.contains("apt-get")),
        "Homebrew must never be sent through sudo: {sudo}"
    );
    let brew = fs::read_to_string(brew_marker).expect("Homebrew update should execute");
    assert!(
        brew.contains("update-if-needed HOME=") && brew.contains(" USER="),
        "Homebrew must retain its current-user environment: {brew}"
    );
    assert!(
        apt_marker.exists(),
        "APT should still execute as the root plan"
    );
}

#[test]
fn failed_maintenance_privilege_preflight_blocks_backends_before_tui_or_native_execution() {
    let dir = temp_dir("maintenance-tui-sudo-preflight-failure");
    let apt_marker = dir.join("apt-executed");
    let snap_marker = dir.join("snap-executed");
    let trace = dir.join("sudo-trace");
    install_fake_apt_phased_upgrade(&dir, &apt_marker);
    install_fake_snap(&dir, &snap_marker, 0);
    install_fake_sudo_trace(&dir, &trace, 1);

    let output = run_allp_pty_with_tui(&dir, &["upgrade", "--yes", "--no-color"], "");

    assert_eq!(output.status.code(), Some(8), "stderr: {}", stderr(&output));
    let rendered = normalized_stdout(&output);
    assert!(rendered.contains("Administrator authentication failed"));
    assert!(
        rendered
            .lines()
            .any(|line| line.contains("APT") && line.contains("Blocked")),
        "APT should be reported as privilege-blocked, not as a native failure: {rendered}"
    );
    assert!(
        rendered
            .lines()
            .any(|line| line.contains("Snap") && line.contains("Blocked")),
        "Snap should be reported as privilege-blocked, not as a native failure: {rendered}"
    );
    assert!(
        !rendered.contains("Failed") && rendered.contains("Results: 3 blocked"),
        "the privilege failure must not be classified as a native backend failure: {rendered}"
    );
    assert!(!rendered.contains("Progress: ["));
    assert!(!rendered.contains("still running"));
    assert!(
        !apt_marker.exists(),
        "APT must not start after failed sudo -v"
    );
    assert!(
        !snap_marker.exists(),
        "Snap must not start after failed sudo -v"
    );
    let trace = fs::read_to_string(trace).expect("preflight should invoke sudo once");
    assert_eq!(trace.lines().collect::<Vec<_>>(), ["-v"]);
}

#[test]
fn sudo_rs_expiry_after_apt_resumes_remaining_operations_in_classic_and_tui() {
    for tui in [false, true] {
        let dir = temp_dir("sudo-rs-after-long-upgrade");
        let apt_marker = dir.join("apt-executed");
        let snap_marker = dir.join("snap-executed");
        let trace = dir.join("sudo-trace");
        install_fake_apt_phased_upgrade(&dir, &apt_marker);
        install_fake_snap(&dir, &snap_marker, 0);
        install_fake_sudo_expiring_session_with_diagnostic(
            &dir,
            &trace,
            &dir.join("tty-mode"),
            0,
            include_str!("fixtures/sudo/credential-expired-sudo-rs.stderr").trim(),
            2,
        );
        let mut args = vec!["upgrade", "--yes", "--no-color"];
        if !tui {
            args.push("--no-tui");
        }
        let output = run_allp_pty_with_tui_after_prompt(
            &dir,
            &args,
            "ALLP_TEST_SUDO_REAUTH_PROMPT",
            "reauthentication-password\n",
        );
        let out = stdout(&output);
        assert!(output.status.success(), "{out}");
        assert!(
            snap_marker.exists(),
            "pending Snap refresh must resume after authentication: {out}"
        );
        assert!(
            !out.contains("administrator authentication unavailable"),
            "{out}"
        );
        let apt = fs::read_to_string(apt_marker).unwrap();
        assert_eq!(
            apt.lines()
                .filter(|line| line.contains("apt-upgrade"))
                .count(),
            1,
            "{apt}"
        );
        let calls = fs::read_to_string(trace).unwrap();
        assert_eq!(
            calls.lines().filter(|line| *line == "argv:-v").count(),
            2,
            "{calls}"
        );
        let upgrade = calls.find("upgrade --with-new-pkgs").unwrap();
        let expired = calls.find("credential-expired").unwrap();
        let refreshed = calls.find("snap refresh").unwrap();
        assert!(upgrade < expired && expired < refreshed, "{calls}");
        assert!(
            calls.contains("reauth-stdio-is-a-tty")
                && calls.contains("reauth-password-read-from-tty"),
            "{calls}"
        );
    }
}

#[test]
fn sudo_rs_expiry_stays_blocked_in_noninteractive_runs_without_prompting() {
    let dir = temp_dir("sudo-rs-noninteractive-expiry");
    let snap_marker = dir.join("snap-executed");
    let trace = dir.join("sudo-trace");
    install_fake_apt_phased_upgrade(&dir, &dir.join("apt-executed"));
    install_fake_snap(&dir, &snap_marker, 0);
    install_fake_sudo_expiring_session_with_diagnostic(
        &dir,
        &trace,
        &dir.join("tty-mode"),
        0,
        include_str!("fixtures/sudo/credential-expired-sudo-rs.stderr").trim(),
        3,
    );
    let output = run_allp(
        &dir,
        &["upgrade", "--yes", "--no-interactive", "--no-color"],
    );
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(8), "{out}");
    assert!(
        !snap_marker.exists(),
        "noninteractive expiry must not run the pending root command"
    );
    let calls = fs::read_to_string(trace).unwrap();
    assert!(!calls.lines().any(|line| line == "argv:-v"), "{calls}");
    assert!(out.contains("Blocked"), "{out}");
}

#[test]
fn maintenance_tui_reauthenticates_after_credential_expiry_and_resumes_cleanly() {
    let dir = temp_dir("maintenance-tui-sudo-credential-expiry");
    let apt_marker = dir.join("apt-executed");
    let snap_marker = dir.join("snap-executed");
    let trace = dir.join("sudo-trace");
    let tty_trace = dir.join("sudo-reauth-tty-mode");
    install_fake_apt_phased_upgrade(&dir, &apt_marker);
    install_fake_snap(&dir, &snap_marker, 0);
    install_fake_sudo_expiring_session(&dir, &trace, &tty_trace, 0);

    let output = run_allp_pty_with_tui_after_prompt(
        &dir,
        &["upgrade", "--yes", "--no-color"],
        "ALLP_TEST_SUDO_REAUTH_PROMPT",
        "reauthentication-password\n",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    let progress = rendered
        .find("Progress: [")
        .expect("live progress should start after initial preflight");
    let reauth_prompt = rendered
        .find("ALLP_TEST_SUDO_REAUTH_PROMPT")
        .expect("expired credentials should invoke a second sudo -v outside the footer");
    assert!(
        progress < reauth_prompt,
        "the credential-expiry prompt should happen after progress has begun"
    );
    let before_prompt = &rendered[..reauth_prompt];
    let footer_clear = before_prompt
        .rfind("\x1b[2K")
        .expect("the progress line should be cleared before reauthentication");
    assert!(
        before_prompt[footer_clear + "\x1b[2K".len()..].ends_with('\n'),
        "the password prompt must start on a fresh line after the footer is cleared: {rendered}"
    );
    let after_reauth = &rendered[reauth_prompt..];
    let resumed_running = after_reauth
        .find("Progress: [")
        .expect("progress should resume with a pending privileged operation");
    assert!(
        resumed_running > 0,
        "no pending operation may begin until the reauthentication prompt is resolved"
    );
    assert!(
        rendered.contains("Upgrade Summary"),
        "the operation should finish normally after reauthentication"
    );
    assert!(
        !rendered.contains("ALLP_TEST_UNEXPECTED_INTERACTIVE_CHILD_PROMPT"),
        "children after reauthentication must remain noninteractive"
    );

    let trace = fs::read_to_string(trace).expect("sudo calls should be traced");
    let lines = trace.lines().collect::<Vec<_>>();
    let interactive_validations = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (*line == "argv:-v").then_some(index))
        .collect::<Vec<_>>();
    assert_eq!(
        interactive_validations.len(),
        2,
        "credential expiry must trigger exactly one additional interactive sudo -v: {trace}"
    );
    let expired = lines
        .iter()
        .position(|line| *line == "credential-expired")
        .expect("the second sudo -n -v should report expired credentials");
    assert!(
        expired < interactive_validations[1],
        "the reauthentication must follow the failed noninteractive validation: {trace}"
    );
    let apt_child = lines
        .iter()
        .position(|line| line.starts_with("argv:-n -- ") && line.contains("apt-get"))
        .expect("APT should run before the simulated credential expiry");
    let snap_child = lines
        .iter()
        .position(|line| line.starts_with("argv:-n -- ") && line.contains("snap refresh"))
        .expect("Snap should run after the reauthentication");
    assert!(
        apt_child < expired && interactive_validations[1] < snap_child,
        "the first child must finish, then sudo must reauthenticate, then the pending child may run: {trace}"
    );
    assert!(
        trace.contains("reauth-stdio-is-a-tty") && trace.contains("reauth-password-read-from-tty"),
        "the second sudo -v must own the real terminal while it reads the password: {trace}"
    );

    let tty_mode = fs::read_to_string(tty_trace).expect("reauthentication should capture TTY mode");
    let flags = tty_mode
        .split(|character: char| character.is_whitespace() || character == ';')
        .collect::<Vec<_>>();
    assert!(flags.contains(&"icanon") && flags.contains(&"echo"));
    assert!(!flags.contains(&"-icanon") && !flags.contains(&"-echo"));
    assert!(
        apt_marker.exists(),
        "APT should have completed before expiry"
    );
    assert!(
        snap_marker.exists(),
        "Snap should resume after reauthentication"
    );
}

#[test]
fn failed_tui_reauthentication_keeps_live_progress_suspended() {
    let dir = temp_dir("maintenance-tui-sudo-reauthentication-failure");
    let apt_marker = dir.join("apt-executed");
    let snap_marker = dir.join("snap-executed");
    let trace = dir.join("sudo-trace");
    let tty_trace = dir.join("sudo-reauth-tty-mode");
    install_fake_apt_phased_upgrade(&dir, &apt_marker);
    install_fake_snap(&dir, &snap_marker, 0);
    install_fake_sudo_expiring_session(&dir, &trace, &tty_trace, 1);

    let output = run_allp_pty_with_tui_after_prompt(
        &dir,
        &["upgrade", "--yes", "--no-color"],
        "ALLP_TEST_SUDO_REAUTH_PROMPT",
        "wrong-password\n",
    );

    assert_eq!(output.status.code(), Some(8), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    let prompt = rendered
        .find("ALLP_TEST_SUDO_REAUTH_PROMPT")
        .expect("the failed reauthentication should own the normal terminal");
    let after_prompt = &rendered[prompt..];
    assert!(
        !after_prompt.contains("Progress: ["),
        "live progress must not resume after failed reauthentication: {rendered}"
    );
    assert!(
        !after_prompt.contains("RUNNING ·"),
        "no subsequent operation may start after failed reauthentication: {rendered}"
    );
    assert!(
        after_prompt.contains("Blocked"),
        "the pending root plan should be classified as blocked: {rendered}"
    );
    assert!(
        apt_marker.exists(),
        "the first root operation should have run"
    );
    assert!(
        !snap_marker.exists(),
        "the pending root operation must not start after failed reauthentication"
    );
    let trace = fs::read_to_string(trace).expect("sudo calls should be traced");
    assert_eq!(
        trace.lines().filter(|line| *line == "argv:-v").count(),
        2,
        "the failed reauthentication must not retry another interactive sudo prompt: {trace}"
    );
}

#[test]
fn maintenance_tui_projects_untrusted_native_terminal_sequences_safely() {
    let dir = temp_dir("maintenance-tui-safe-output");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    write_executable(
        &dir,
        "apt-get",
        r#"#!/bin/sh
if [ "$1" = "-o" ]; then shift 2; fi
if [ "$1" = "update" ]; then
  printf '\033[31mtrusted native output\033[0m\n'
  printf '\033]0;untrusted terminal title\007'
  exit 0
fi
exit 0
"#,
    );

    let output = run_allp_pty_with_tui(
        &dir,
        &["update", "--from", "apt", "--yes", "--no-color"],
        "",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    assert!(rendered.contains("trusted native output"));
    assert!(!rendered.contains("\x1b[31m"));
    assert!(!rendered.contains("\x1b]0;"));
    assert!(!rendered.contains("untrusted terminal title"));
}

#[test]
fn maintenance_tui_reviews_and_tracks_a_follow_up_upgrade_queue() {
    let dir = temp_dir("maintenance-tui-follow-up");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        true,
        0,
        r#"{"formulae":[{"name":"git","pinned":false}],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp_pty_with_tui(
        &dir,
        &["upgrade", "--from", "brew", "--yes", "--no-color"],
        "",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    assert!(rendered.contains("Planned Operation"));
    assert!(rendered.contains("Homebrew"));
    assert!(!rendered.contains("FOLLOW-UP PLAN"));
    assert!(!rendered.contains("QUEUE EXTENDED"));
    assert!(rendered.contains("2/2"));
    let executed = fs::read_to_string(marker).expect("refresh and upgrade should run");
    assert!(executed.contains("update-if-needed"));
    assert!(executed.contains("upgrade no_auto=1"));
}

#[test]
fn no_tui_keeps_the_classic_maintenance_stream_in_a_pty() {
    let dir = temp_dir("maintenance-no-tui");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_phased_upgrade(&dir, &marker);

    let output = run_allp_pty_with_tui(
        &dir,
        &[
            "update",
            "--from",
            "apt",
            "--yes",
            "--skip-self-update",
            "--no-tui",
        ],
        "",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    assert!(!rendered.contains("Progress: ["));
    assert!(rendered.contains("APT update started"));
    assert!(rendered.contains("apt update native output"));
}

#[test]
fn no_interactive_keeps_the_classic_maintenance_stream_in_a_pty() {
    let dir = temp_dir("maintenance-no-interactive");
    let marker = dir.join("executed");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt_phased_upgrade(&dir, &marker);

    let output = run_allp_pty_with_tui(
        &dir,
        &[
            "update",
            "--from",
            "apt",
            "--yes",
            "--skip-self-update",
            "--no-interactive",
        ],
        "",
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let rendered = stdout(&output);
    assert!(!rendered.contains("Progress: ["));
    assert!(rendered.contains("APT update started"));
    assert!(rendered.contains("apt update native output"));
}

#[test]
fn homebrew_zero_exit_download_error_blocks_upgrade_and_freshness_in_classic_and_tui() {
    for tui in [false, true] {
        for stream in ["1", "2"] {
            let dir = temp_dir("brew-zero-exit-download-error");
            let marker = dir.join("brew-commands");
            write_executable(
                &dir,
                "brew",
                &format!(
                    r#"#!/bin/sh
case "$1" in
 --version) echo 'Homebrew 6.0.15' ;;
 --prefix) echo '{}' ;;
 help) exit 0 ;;
 update-if-needed|update)
   echo "$1" >> '{}'
   printf '%s\n' '{}'
   printf '\033[31mError:\033[0m Failed to download Homebrew metadata!\n' >&{stream}
   exit 0 ;;
 outdated) echo outdated >> '{}'; echo '{{"formulae":[],"casks":[]}}' ;;
 upgrade) echo upgrade >> '{}' ;;
esac
"#,
                    dir.display(),
                    marker.display(),
                    include_str!("fixtures/homebrew/update-download-error.txt").trim(),
                    marker.display(),
                    marker.display(),
                ),
            );
            let args = ["upgrade", "--from", "brew", "--yes", "--no-color"];
            let output = if tui {
                run_allp_pty_with_tui(&dir, &args, "")
            } else {
                run_allp(&dir, &args)
            };
            let out = stdout(&output);
            assert_eq!(output.status.code(), Some(8), "{out}");
            assert!(out.contains("Failed to download"), "{out}");
            assert!(out.contains("required metadata refresh failed"), "{out}");
            assert!(!out.contains("Homebrew metadata refreshed"), "{out}");
            assert!(!out.contains("no outdated formulae or casks"), "{out}");
            let commands = fs::read_to_string(marker).unwrap();
            assert!(!commands.contains("outdated"), "{commands}");
            assert!(!commands.contains("upgrade"), "{commands}");
            let state = dir.join("xdg-state/allp/backend-metadata-refresh.json");
            assert!(!state.exists(), "failed metadata must not be marked fresh");
        }
    }
}

#[test]
fn homebrew_update_prefers_update_if_needed() {
    let dir = temp_dir("brew-update-if-needed");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        true,
        0,
        r#"{"formulae":[],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "brew",
            "--dry-run",
            "--skip-self-update",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("brew update-if-needed"));
    assert!(!stdout(&output).contains("brew update\n"));
    assert!(stdout(&output).contains("HOMEBREW_NO_UPDATE_REPORT_NEW=1"));
}

#[test]
fn homebrew_update_falls_back_only_after_capability_probe() {
    let dir = temp_dir("brew-update-fallback");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        false,
        0,
        r#"{"formulae":[],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "brew",
            "--dry-run",
            "--skip-self-update",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("brew update"));
    assert!(!stdout(&output).contains("brew update-if-needed"));
    assert!(stdout(&output).contains("HOMEBREW_NO_UPDATE_REPORT_NEW=1"));
}

#[test]
fn homebrew_empty_outdated_state_skips_upgrade() {
    let dir = temp_dir("brew-empty-upgrade");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        true,
        0,
        r#"{"formulae":[],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp(&dir, &["upgrade", "--from", "brew", "--yes", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("no outdated formulae or casks"));
    let executed = fs::read_to_string(marker).expect("Homebrew probes should be recorded");
    assert!(executed.contains("outdated no_auto=1"));
    assert!(!executed.contains("upgrade no_auto="));
}

#[test]
fn homebrew_upgrade_suppresses_auto_update_and_post_verifies() {
    let dir = temp_dir("brew-verified-upgrade");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        true,
        0,
        r#"{"formulae":[{"name":"git","pinned":false}],"casks":[{"name":"firefox"}]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp(&dir, &["upgrade", "--from", "brew", "--yes", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let executed = fs::read_to_string(marker).expect("Homebrew operations should be recorded");
    assert_eq!(executed.matches("outdated no_auto=1").count(), 2);
    assert!(executed.contains("upgrade no_auto=1 args=upgrade --no-ask"));
    assert!(stdout(&output).contains("updated: 2"));
    assert!(stdout(&output).contains("remaining: 0"));
}

#[test]
fn homebrew_pre_execution_validation_failure_defers_dependent_upgrade() {
    let dir = temp_dir("brew-pre-execution-validation");
    let version_seen = dir.join("version-seen");
    let mutation_marker = dir.join("mutation-executed");
    write_executable(
        &dir,
        "brew",
        &format!(
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  if [ -f '{version_seen}' ]; then
    printf '%s\n' 'brew became unavailable' >&2
    exit 1
  fi
  /usr/bin/touch '{version_seen}'
  printf '%s\n' 'Homebrew 6.0.15'
  exit 0
fi
if [ "$1" = "--prefix" ]; then
  printf '%s\n' '{prefix}'
  exit 0
fi
if [ "$1" = "help" ] && [ "$2" = "update-if-needed" ]; then
  exit 0
fi
if [ "$1" = "update-if-needed" ] || [ "$1" = "update" ] || [ "$1" = "outdated" ] || [ "$1" = "upgrade" ]; then
  printf '%s\n' "$*" >> '{mutation_marker}'
  exit 0
fi
exit 0
"#,
            version_seen = version_seen.display(),
            prefix = dir.display(),
            mutation_marker = mutation_marker.display(),
        ),
    );

    let output = run_allp(&dir, &["upgrade", "--from", "brew", "--yes", "--no-color"]);

    assert_eq!(output.status.code(), Some(8));
    let output = stdout(&output);
    assert!(output.contains("pre-execution validation failed"));
    assert!(output.contains("Deferred"));
    assert!(output.contains("required metadata refresh failed"));
    assert!(
        !mutation_marker.exists(),
        "neither metadata mutation nor dependent upgrade may execute"
    );
}

#[test]
fn homebrew_update_contention_is_busy_without_lock_deletion() {
    let dir = temp_dir("brew-busy");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        true,
        11,
        r#"{"formulae":[],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "brew",
            "--yes",
            "--skip-self-update",
            "--no-color",
        ],
    );

    assert_eq!(output.status.code(), Some(8));
    assert!(stdout(&output).contains("Busy"));
    assert!(stdout(&output).contains("Do not remove the lock file"));
}

#[test]
fn homebrew_exit_130_is_cancelled() {
    let dir = temp_dir("brew-cancelled");
    let marker = dir.join("executed");
    install_fake_homebrew(
        &dir,
        &marker,
        true,
        130,
        r#"{"formulae":[],"casks":[]}"#,
        r#"{"formulae":[],"casks":[]}"#,
    );

    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "brew",
            "--yes",
            "--skip-self-update",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("Cancelled"));
    assert!(stdout(&output).contains("interrupted by user"));
}

#[test]
fn snap_and_flatpak_update_do_not_run_combined_upgrade_operations() {
    let snap_dir = temp_dir("snap-update-not-applicable");
    let snap_marker = snap_dir.join("executed");
    install_fake_snap(&snap_dir, &snap_marker, 0);

    let snap = run_allp(
        &snap_dir,
        &["update", "--from", "snap", "--yes", "--no-color"],
    );

    assert!(snap.status.success(), "stderr: {}", stderr(&snap));
    let snap_out = stdout(&snap);
    assert!(snap_out.contains("Snap"));
    assert!(snap_out.contains("Not applicable"));
    assert!(snap_out.contains("installed snap refresh is handled by `allp upgrade`"));
    assert!(
        !snap_marker.exists(),
        "metadata-only update must not run snap refresh"
    );

    let flatpak_dir = temp_dir("flatpak-update-not-applicable");
    install_fake_flatpak(&flatpak_dir);

    let flatpak = run_allp(
        &flatpak_dir,
        &["update", "--from", "flatpak", "--yes", "--no-color"],
    );

    assert!(flatpak.status.success(), "stderr: {}", stderr(&flatpak));
    let flatpak_out = stdout(&flatpak);
    assert!(flatpak_out.contains("Flatpak"));
    assert!(flatpak_out.contains("Not applicable"));
    assert!(flatpak_out.contains("installed Flatpak updates are handled by `allp upgrade`"));
    assert!(!flatpak_out.contains("Nothing to do."));
}

#[test]
fn snap_multicall_symlink_keeps_cli_identity_across_repeated_maintenance() {
    let dir = temp_dir("snap-multicall-identity");
    let marker = dir.join("executed");
    install_fake_sudo_trace(&dir, &dir.join("sudo-trace"), 0);
    write_executable(
        &dir,
        "snapd",
        &format!(
            r#"#!/bin/sh
case "$0" in
  */snap) ;;
  *) printf '%s\n' 'cannot run daemon: fatal: could not lock state file: timeout for state lock file expired' >&2; exit 1 ;;
esac
if [ "$1" = "version" ]; then
  printf '%s\n' 'snap 2.77' 'snapd 2.77'
elif [ "$1" = "refresh" ]; then
  printf '%s\n' "$0 refresh" >> '{}'
  printf '%s\n' 'All snaps up to date.'
fi
"#,
            marker.display()
        ),
    );
    std::os::unix::fs::symlink("snapd", dir.join("snap")).expect("multicall symlink");
    for _ in 0..3 {
        let output = run_allp(
            &dir,
            &[
                "upgrade",
                "--from",
                "snap",
                "--yes",
                "--no-tui",
                "--no-color",
            ],
        );
        assert!(
            output.status.success(),
            "{} {}",
            stdout(&output),
            stderr(&output)
        );
        assert!(stdout(&output).contains("Up to date · all snaps up to date"));
    }
    let output = run_allp_pty_with_tui(
        &dir,
        &["upgrade", "--from", "snap", "--yes", "--no-color"],
        "",
    );
    assert!(
        output.status.success(),
        "{} {}",
        stdout(&output),
        stderr(&output)
    );
    let executions = fs::read_to_string(marker).expect("native CLI invocations");
    assert_eq!(executions.lines().count(), 4);
    assert!(executions
        .lines()
        .all(|line| line.ends_with("/snap refresh")));
    let trace = fs::read_to_string(dir.join("sudo-trace")).expect("sudo trace");
    assert!(!trace.contains("/snapd refresh"));
}

#[test]
fn snap_state_lock_timeout_is_busy_not_daemon_unavailable() {
    let dir = temp_dir("snap-state-lock-busy");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    write_executable(
        &dir,
        "snap",
        r#"#!/bin/sh
if [ "$1" = "version" ]; then
  printf '%s\n' 'snap 2.77' 'snapd 2.77'
  exit 0
fi
printf '%s\n' 'cannot run daemon: fatal: could not lock state file: timeout for state lock file expired' >&2
exit 1
"#,
    );
    let output = run_allp(&dir, &["upgrade", "--from", "snap", "--yes", "--no-color"]);
    assert!(!output.status.success());
    let out = stdout(&output);
    assert!(out.contains("Snap") && out.contains("Busy"), "{out}");
    assert!(out.contains("Do not remove the lock file"), "{out}");
    assert!(!out.contains("Snap daemon is unavailable"), "{out}");
}

#[test]
fn snap_and_flatpak_upgrade_up_to_date_outputs_are_not_generic_completed() {
    let snap_dir = temp_dir("snap-up-to-date");
    let snap_marker = snap_dir.join("executed");
    let sudo_marker = snap_dir.join("sudo-called");
    install_fake_sudo_marker(&snap_dir, &sudo_marker);
    install_fake_snap(&snap_dir, &snap_marker, 0);

    let snap = run_allp(
        &snap_dir,
        &["upgrade", "--from", "snap", "--yes", "--no-color"],
    );

    assert!(snap.status.success(), "stderr: {}", stderr(&snap));
    let snap_out = stdout(&snap);
    assert!(snap_out.contains("All snaps up to date."));
    assert!(snap_out.contains("Snap"));
    assert!(snap_out.contains("Up to date · all snaps up to date"));
    assert!(!snap_out.contains("Snap           Completed"));

    let flatpak_dir = temp_dir("flatpak-up-to-date");
    install_fake_sudo_marker(&flatpak_dir, &flatpak_dir.join("sudo-called"));
    write_executable(
        &flatpak_dir,
        "flatpak",
        r#"#!/bin/sh
case "$1" in
  remotes) printf 'flathub\thttps://flathub.org/repo/\n' ;;
  update) printf '%s\n' 'Looking for updates…' 'Nothing to update.' ;;
esac
"#,
    );

    let flatpak = run_allp(
        &flatpak_dir,
        &["upgrade", "--from", "flatpak", "--yes", "--no-color"],
    );

    assert!(flatpak.status.success(), "stderr: {}", stderr(&flatpak));
    let flatpak_out = stdout(&flatpak);
    assert!(flatpak_out.contains("Nothing to update."));
    for scope in ["User", "System"] {
        assert!(flatpak_out.lines().any(|line| {
            line.contains(&format!("Flatpak ({scope})"))
                && line.contains("Up to date · nothing to update")
        }));
    }
    assert!(flatpak_out.contains("Outcome: finished"));
    assert!(!flatpak_out.contains("0 completed"));
    assert!(flatpak_out.contains("2 up to date"));
}

#[test]
fn flatpak_missing_executable_bootstrap_is_planned_before_dry_run() {
    let dir = temp_dir("flatpak-bootstrap-plan");
    let marker = dir.join("executed");
    install_fake_flatpak_bootstrap_provider(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "org.telegram.desktop",
            "--from",
            "flatpak",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Install required component flatpak"));
    assert!(out.contains("apt-get install flatpak"));
    assert!(!marker.exists(), "dry run must not bootstrap Flatpak");
}

#[test]
fn yes_without_allow_bootstrap_does_not_install_missing_flatpak() {
    let dir = temp_dir("flatpak-bootstrap-policy");
    let marker = dir.join("executed");
    install_fake_flatpak_bootstrap_provider(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "org.telegram.desktop",
            "--from",
            "flatpak",
            "--yes",
            "--no-interactive",
            "--no-color",
        ],
    );

    assert!(!output.status.success());
    assert!(stderr(&output).contains("--yes --allow-bootstrap"));
    assert!(!marker.exists(), "--yes alone must not bootstrap Flatpak");
}

#[test]
fn approved_flatpak_bootstrap_refreshes_capabilities_without_adding_flathub() {
    let dir = temp_dir("flatpak-bootstrap-refresh");
    let marker = dir.join("executed");
    install_fake_flatpak_bootstrap_provider(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "install",
            "org.telegram.desktop",
            "--from",
            "flatpak",
            "--yes",
            "--allow-bootstrap",
            "--no-interactive",
            "--no-color",
        ],
    );

    assert!(
        !output.status.success(),
        "no remote should leave no package result"
    );
    let actions = fs::read_to_string(&marker).expect("bootstrap actions should be recorded");
    assert!(actions.contains("bootstrap-flatpak"));
    assert!(actions.contains("remotes-probed"));
    assert!(!actions.contains("remote-added"));
    assert!(stderr(&output).contains("was not found"));
}

#[test]
fn flatpak_unavailable_is_reported_in_combined_search_summary() {
    let dir = temp_dir("flatpak-unavailable-summary");
    let marker = dir.join("marker");
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(
        &dir,
        &["search", "telegram", "--scope", "apps", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Search Summary"));
    assert!(out.contains("Flatpak unavailable · executable not found"));
}

#[test]
fn flatpak_no_configured_remotes_is_reported_without_searching_catalog() {
    let dir = temp_dir("flatpak-no-remotes");
    install_fake_flatpak_no_remotes(&dir);

    let output = run_allp(
        &dir,
        &["search", "telegram", "--from", "flatpak", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Flatpak skipped · no configured remotes"));
    assert!(!out.contains("search should not run without remotes"));
}

#[test]
fn flatpak_native_search_failure_is_reported_without_suppressing_apt() {
    let dir = temp_dir("flatpak-search-failure");
    let marker = dir.join("marker");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_flatpak_search_failure(&dir);

    let output = run_allp(
        &dir,
        &["search", "telegram", "--scope", "apps", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("APT"));
    assert!(out.contains("Search Summary"));
    assert!(out.contains("Flatpak search failed · remote flathub is temporarily unavailable"));
}

#[test]
fn flatpak_telegram_result_is_included_in_combined_apps_search() {
    let dir = temp_dir("flatpak-telegram");
    let marker = dir.join("flatpak-commands");
    install_fake_apt(&dir, &dir.join("apt-marker"), 0, 0);
    install_fake_snap(&dir, &dir.join("snap-marker"), 0);
    install_fake_flatpak_with_marker(&dir, &marker);

    let output = run_allp(
        &dir,
        &["search", "telegram", "--scope", "apps", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("org.telegram.desktop"));
    assert!(out.contains("(Telegram Desktop)"));
    assert!(out.contains("flathub"));
    assert!(out.contains("Search Summary"));
    assert!(out.contains("Flatpak  1 result") || out.contains("Flatpak 1 result"));
    let commands = fs::read_to_string(marker).expect("flatpak commands should be recorded");
    assert!(commands.contains("remotes --user --columns=name,title,url,filter,options"));
    assert!(commands.contains(
        "search telegram --user --columns=application,name,description,version,branch,remotes"
    ));
}

#[test]
fn execution_progress_wraps_native_output_without_heartbeat_in_non_tty() {
    let dir = temp_dir("apt-progress");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_sudo_marker(&dir, &sudo_marker);
    install_fake_apt_phased_upgrade(&dir, &marker);

    let output = run_allp(&dir, &["update", "--from", "apt", "--yes", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(out.contains("apt update native output"));
    assert!(err.contains("● [1/1] APT update started"));
    assert!(err.contains("✔ [1/1] APT finished in"));
    assert!(err.contains("Result: Completed"));
    assert!(!err.contains("still running"));
}

#[test]
fn update_statuses_are_normalized_and_unavailable_tools_are_hidden_by_default() {
    let dir = temp_dir("normalized-statuses");
    install_fake_python_runtime_only(&dir);
    install_fake_node_up_to_date(&dir);

    let normal = run_allp(
        &dir,
        &["update", "--scope", "dev", "--dry-run", "--no-color"],
    );

    assert!(normal.status.success(), "stderr: {}", stderr(&normal));
    let out = stdout(&normal);
    assert!(out.contains("Selected for execution: none"));
    assert!(out.contains("npm global"));
    assert!(out.contains("Up to date"));
    assert!(out.contains("npm project"));
    assert!(out.contains("Not applicable"));
    assert!(out.contains("pip environment"));
    assert!(out.contains("Protected"));
    assert!(!out.contains("Skipped · Skipped"));
    assert!(!out.contains("pipx tools"));
    assert!(!out.contains("uv tools"));
    assert!(!out.contains("pnpm"));
    assert!(!out.contains("Yarn"));

    let verbose = run_allp(
        &dir,
        &[
            "update",
            "--scope",
            "dev",
            "--dry-run",
            "--verbose",
            "--no-color",
        ],
    );
    assert!(verbose.status.success(), "stderr: {}", stderr(&verbose));
    let verbose_out = stdout(&verbose);
    assert!(verbose_out.contains("pipx tools"));
    assert!(verbose_out.contains("Unavailable"));
    assert!(verbose_out.contains("uv tools"));
    assert!(verbose_out.contains("pnpm"));
    assert!(verbose_out.contains("Yarn"));
}

#[test]
fn update_json_contains_normalized_non_actionable_statuses() {
    let dir = temp_dir("normalized-statuses-json");
    install_fake_python_runtime_only(&dir);
    install_fake_node_up_to_date(&dir);

    let output = run_allp(&dir, &["update", "--scope", "dev", "--dry-run", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let json: Value = serde_json::from_slice(&output.stdout).expect("JSON should parse");
    let statuses = json["results"]
        .as_array()
        .expect("results should be an array")
        .iter()
        .map(|record| record["status"].as_str().unwrap_or_default())
        .collect::<Vec<_>>();
    assert!(statuses.contains(&"up_to_date"));
    assert!(statuses.contains(&"not_applicable"));
    assert!(statuses.contains(&"protected"));
    assert!(statuses.contains(&"unavailable"));
}

#[test]
fn user_scoped_flatpak_upgrade_does_not_print_root_privilege_notice() {
    let dir = temp_dir("flatpak-update");
    install_fake_flatpak(&dir);

    let output = run_allp(
        &dir,
        &["upgrade", "--from", "flatpak", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(!stderr(&output).contains("Root-required"));
    assert!(stdout(&output).contains("Privilege: Current user"));
}

#[test]
fn apt_upgrade_reports_unnamed_deferred_packages() {
    let dir = temp_dir("apt-unnamed-deferrals");
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);
    write_executable(
        &dir,
        "apt-get",
        "#!/bin/sh\nif [ \"$3\" = upgrade ]; then\n  echo '0 upgraded, 0 newly installed, 0 to remove and 4 not upgraded.'\nfi\n",
    );
    let output = run_allp(&dir, &["upgrade", "--from", "apt", "--yes", "--no-color"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout(&output)
        .lines()
        .any(|line| { line.contains("Deferred") && line.contains("4 packages not upgraded") }));
}

#[test]
fn update_no_interactive_requires_confirmation_before_execution() {
    let dir = temp_dir("update-confirmation");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_sudo_marker(&dir, &sudo_marker);
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(&dir, &["update", "--from", "apt", "--no-interactive"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        !marker.exists(),
        "update must not execute without confirmation"
    );
    assert!(
        !sudo_marker.exists(),
        "update must not invoke sudo without confirmation"
    );
    assert!(stderr(&output).contains("confirmation required"));
    assert!(stdout(&output).contains("Planned Operation"));
}

#[test]
fn yes_bypasses_only_allp_confirmation_and_does_not_add_native_yes_flags() {
    let dir = temp_dir("yes-install");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_sudo_marker(&dir, &sudo_marker);
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(
        &dir,
        &["install", "git", "--from", "apt", "--yes", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let executed = fs::read_to_string(&marker).expect("fake apt should execute");
    assert!(executed.contains("install -- git"));
    assert!(!executed.contains(" -y"));
    assert!(!executed.contains("--assumeyes"));
    assert!(sudo_marker.exists(), "root-required child should use sudo");
}

#[test]
fn remove_execution_progress_wraps_native_operation() {
    let dir = temp_dir("remove-progress");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_sudo_marker(&dir, &sudo_marker);
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(
        &dir,
        &["remove", "git", "--from", "apt", "--yes", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let err = stderr(&output);
    assert!(err.contains("● [1/1] APT remove started"));
    assert!(err.contains("✔ [1/1] APT finished in"));
    let executed = fs::read_to_string(&marker).expect("fake apt remove should execute");
    assert!(executed.contains("remove -- git"));
}

#[test]
fn upgrade_no_interactive_defaults_to_no_without_yes() {
    let dir = temp_dir("upgrade-confirmation");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(&dir, &["upgrade", "--from", "apt", "--no-color"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(!marker.exists(), "upgrade must not execute without --yes");
    assert!(stderr(&output).contains("confirmation required"));
    assert!(stdout(&output).contains("Planned Operation"));
}

#[test]
fn npm_project_update_plan_inspects_outdated_and_never_uses_npx_update() {
    let dir = temp_dir("npm-project-update");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);
    let project = temp_dir("npm-project");
    fs::write(
        project.join("package.json"),
        r#"{"dependencies":{"typescript":"^5.0.0"}}"#,
    )
    .expect("package manifest should be written");
    fs::write(project.join("package-lock.json"), "{}").expect("lockfile should be written");

    let output = run_allp_in(
        &dir,
        &project,
        &[
            "update",
            "--from",
            "npm",
            "--target",
            "project",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(!marker.exists(), "dry run must not execute npm update");
    let out = stdout(&output);
    assert!(out.contains("npm project"));
    assert!(out.contains("npm update"));
    assert!(out.contains("package-lock.json"));
    assert!(!out.contains("npx update"));
}

#[test]
fn npm_project_discovery_stays_inside_the_current_git_checkout() {
    let dir = temp_dir("node-project-boundary");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);
    let parent = temp_dir("node-project-parent");
    fs::write(parent.join("package.json"), "{}").unwrap();
    let checkout = parent.join("checkout");
    fs::create_dir(&checkout).unwrap();
    fs::write(checkout.join(".git"), "gitdir: /path/to/worktree\n").unwrap();

    let output = run_allp_in(
        &dir,
        &checkout,
        &[
            "update",
            "--from",
            "npm",
            "--target",
            "project",
            "--dry-run",
        ],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.lines().any(|line| {
        line.contains("npm project") && line.contains("no project manifest found")
    }));
    assert!(!out.contains("npm update"));
}

#[test]
fn npm_outdated_errors_are_not_treated_as_available_updates() {
    let dir = temp_dir("npm-outdated-error");
    write_executable(
        &dir,
        "npm",
        r#"#!/bin/sh
if [ "$1" = "outdated" ]; then
  printf '%s\n' '{"error":{"code":"ENOTFOUND","summary":"registry unavailable"}}'
  exit 1
fi
exit 0
"#,
    );
    let output = run_allp(
        &dir,
        &[
            "upgrade",
            "--from",
            "npm",
            "--target",
            "global",
            "--dry-run",
        ],
    );
    assert_eq!(output.status.code(), Some(8));
    assert!(stdout(&output).contains("registry unavailable"));
    assert!(!stdout(&output).contains("npm update --global"));
}

#[test]
fn npm_global_update_uses_npm_update_global() {
    let dir = temp_dir("npm-global-update");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);

    let output = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "npm",
            "--target",
            "global",
            "--dry-run",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("npm global"));
    assert!(out.contains("npm update --global"));
    assert!(
        !marker.exists(),
        "dry run must not execute npm global update"
    );
}

#[test]
fn node_runtime_and_cli_components_are_separate_from_package_targets() {
    let root = temp_dir("nvm-node-components");
    let bin = install_fake_nvm_node_runtime(&root);

    let output = run_allp(
        &bin,
        &["update", "--from", "node", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Node.js runtime"));
    assert!(out.contains("owner: nvm"));
    assert!(out.contains("installed versions: v20.11.1"));
    for (cli, version) in [("npm CLI", "11.9.0"), ("Corepack", "0.31.0")] {
        assert!(out.lines().any(|line| {
            line.contains(cli) && line.contains("Not applicable") && line.contains(version)
        }));
    }
    assert!(out.contains("npm global"));
    assert!(out.contains("npm project"));
    assert!(out.contains("Selected for execution: none"));
    assert!(!out.contains("npx update"));
    assert!(!out.contains("Node.js runtime\n   Action"));
    assert!(!out.contains("npm update --global\n   Privilege: Current user\n○ Node.js runtime"));
}

#[test]
fn unknown_node_runtime_ownership_is_protected_and_not_planned() {
    let dir = temp_dir("unknown-node-runtime");
    install_fake_unknown_node_runtime(&dir);

    let output = run_allp(
        &dir,
        &["upgrade", "--from", "node", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Node.js runtime"));
    assert!(out.contains("Protected"));
    assert!(out.contains("owner: unknown"));
    assert!(out.contains("runtime will not be modified automatically"));
    assert!(out.contains("Selected for execution: none"));
}

#[test]
fn pnpm_and_yarn_upgrade_plans_use_native_version_specific_commands() {
    let dir = temp_dir("node-upgrade-plans");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);
    let project = temp_dir("node-project");
    fs::write(
        project.join("package.json"),
        r#"{"packageManager":"yarn@1.22.22"}"#,
    )
    .expect("package manifest should be written");
    fs::write(project.join("pnpm-lock.yaml"), "lockfileVersion: '9'")
        .expect("pnpm lockfile should be written");
    fs::write(project.join("yarn.lock"), "# yarn").expect("yarn lockfile should be written");

    let pnpm = run_allp_in(
        &dir,
        &project,
        &[
            "upgrade",
            "--from",
            "pnpm",
            "--target",
            "project",
            "--dry-run",
            "--no-color",
        ],
    );
    assert!(pnpm.status.success(), "stderr: {}", stderr(&pnpm));
    assert!(stdout(&pnpm).contains("pnpm update --latest"));

    let yarn = run_allp_in(
        &dir,
        &project,
        &[
            "upgrade",
            "--from",
            "yarn",
            "--target",
            "project",
            "--dry-run",
            "--no-color",
        ],
    );
    assert!(yarn.status.success(), "stderr: {}", stderr(&yarn));
    assert!(stdout(&yarn).contains("yarn upgrade --latest"));

    let automatic = run_allp_in(
        &dir,
        &project,
        &[
            "upgrade",
            "--from",
            "node",
            "--target",
            "project",
            "--dry-run",
        ],
    );
    assert!(automatic.status.success(), "stderr: {}", stderr(&automatic));
    let automatic = stdout(&automatic);
    assert!(automatic.contains("yarn upgrade --latest"));
    assert!(!automatic.contains("npm update"));
    assert!(!automatic.contains("pnpm update"));
    assert!(!marker.exists(), "dry run must not execute pnpm or yarn");
}

#[test]
fn pnpm_workspace_is_planned_once_from_a_member_directory() {
    let dir = temp_dir("pnpm-workspace-update");
    let marker = dir.join("executed");
    install_fake_node(&dir, &marker);
    write_executable(
        &dir,
        "pnpm",
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo '11.25.0'; exit 0; fi
if [ "$1" = "--recursive" ] && [ "$2" = "outdated" ] && [ -f pnpm-workspace.yaml ]; then
  printf '%s\n' '{"typescript":{"current":"5.0.0","latest":"5.2.0"}}'
  exit 1
fi
if [ "$1" = "outdated" ] && [ "$2" = "--global" ]; then echo '{}'; exit 0; fi
printf 'unexpected pnpm command: %s\n' "$*" >&2
exit 42
"#,
    );
    let workspace = temp_dir("pnpm-workspace-root");
    fs::write(workspace.join("package.json"), "{}").unwrap();
    fs::write(
        workspace.join("pnpm-workspace.yaml"),
        "packages: ['packages/*']",
    )
    .unwrap();
    let member = workspace.join("packages/app");
    fs::create_dir_all(&member).unwrap();
    fs::write(member.join("package.json"), "{}").unwrap();

    let output = run_allp_in(&dir, &member, &["upgrade", "--from", "pnpm", "--dry-run"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert_eq!(out.matches("pnpm --recursive update --latest").count(), 1);
    assert!(!out.contains("pnpm project"));
    assert!(!marker.exists());
}

#[test]
fn pnpm_does_not_plan_a_project_update_for_empty_or_invalid_reports() {
    let dir = temp_dir("pnpm-no-project-update");
    let project = temp_dir("pnpm-empty-project");
    install_fake_node(&dir, &dir.join("executed"));
    fs::write(project.join("package.json"), "{}").unwrap();
    let args = [
        "upgrade",
        "--from",
        "pnpm",
        "--target",
        "project",
        "--dry-run",
    ];

    write_executable(
        &dir,
        "pnpm",
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo '11.25.0'; else echo '{}'; fi\n",
    );
    let empty = run_allp_in(&dir, &project, &args);
    assert!(empty.status.success(), "stderr: {}", stderr(&empty));
    assert!(stdout(&empty).contains("pnpm reported no outdated dependencies"));
    assert!(!stdout(&empty).contains("pnpm update --latest"));

    write_executable(&dir, "pnpm", "#!/bin/sh\nif [ \"$1\" = --version ]; then echo '11.25.0'; exit 0; fi\necho 'broken report'\nexit 1\n");
    let invalid = run_allp_in(&dir, &project, &args);
    assert_eq!(invalid.status.code(), Some(8));
    assert!(stdout(&invalid).contains("broken report"));
    assert!(!stdout(&invalid).contains("pnpm update --latest"));
}

#[test]
fn python_update_targets_plan_pip_pipx_and_uv_without_sudo() {
    let dir = temp_dir("python-update-targets");
    let marker = dir.join("executed");
    install_fake_python(&dir, &marker);
    let project = temp_dir("python-project");
    let venv = project.join(".venv");
    fs::create_dir_all(venv.join("bin")).expect("fake venv should be created");
    fs::write(venv.join("pyvenv.cfg"), "home = /usr/bin\n").unwrap();
    fs::copy(dir.join("python3"), venv.join("bin/python3")).unwrap();

    let pip = run_allp_in_with_env(
        &dir,
        &project,
        &[
            "update",
            "--from",
            "pip",
            "--target",
            "environment",
            "--dry-run",
            "--no-color",
        ],
        &[("VIRTUAL_ENV", &venv)],
    );
    assert!(pip.status.success(), "stderr: {}", stderr(&pip));
    let pip_out = stdout(&pip);
    assert!(pip_out.contains("pip environment"));
    assert!(pip_out.contains(".venv/bin/python3 -m pip install"));
    assert!(pip_out.contains("python3 -m pip install --upgrade requests"));
    assert!(pip_out.contains("Privilege: Current user"));

    let pipx = run_allp(
        &dir,
        &[
            "update",
            "--from",
            "pipx",
            "--target",
            "tools",
            "--dry-run",
            "--no-color",
        ],
    );
    assert!(pipx.status.success(), "stderr: {}", stderr(&pipx));
    assert!(stdout(&pipx).contains("pipx upgrade-all"));

    let uv = run_allp(
        &dir,
        &[
            "upgrade",
            "--from",
            "uv",
            "--target",
            "tools",
            "--dry-run",
            "--no-color",
        ],
    );
    assert!(uv.status.success(), "stderr: {}", stderr(&uv));
    assert!(stdout(&uv).contains("uv tool upgrade --all"));
    assert!(
        !marker.exists(),
        "dry run must not execute pip, pipx, or uv mutations"
    );
}

#[test]
fn python_without_pip_can_search_pypi_and_select_an_available_installer() {
    let dir = temp_dir("python-pypi-without-pip");
    write_executable(
        &dir,
        "python3",
        r#"#!/bin/sh
case "$1" in
  -m) printf '%s\n' 'No module named pip' >&2; exit 1 ;;
  -I)
    if [ "$4" = demo-tool ]; then
      printf '%s\n' '{"name":"demo-tool","version":"1.2.3","summary":"Demo CLI"}'
    else
      printf '%s\n' null
    fi ;;
esac
"#,
    );
    write_executable(&dir, "pipx", "#!/bin/sh\nexit 99\n");

    let search = run_allp(&dir, &["search", "demo-tool", "--from", "python", "--json"]);
    let report: Value = serde_json::from_slice(&search.stdout).unwrap();
    assert_eq!(report["complete"], true);
    assert_eq!(
        report["results"]["candidates"][0]["installers"],
        serde_json::json!(["pipx"])
    );
    let info = run_allp(&dir, &["info", "demo-tool", "--from", "python"]);
    assert!(info.status.success(), "{}", stderr(&info));
    assert!(stdout(&info).contains("Demo CLI"));
    let tool = run_allp(
        &dir,
        &["install", "demo-tool", "--from", "pipx", "--dry-run"],
    );
    assert!(tool.status.success(), "{}", stderr(&tool));
    assert!(stdout(&tool).contains("pipx install demo-tool"));
    let missing = run_allp(
        &dir,
        &["install", "demo-tool", "--from", "pip", "--dry-run"],
    );
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("python3 -m venv .venv"));
    let list = run_allp(&dir, &["list", "--from", "pip", "--json"]);
    let report: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(report["complete"], false);
    assert!(report["issues"][0]["message"]
        .as_str()
        .unwrap()
        .contains("python3 -m venv .venv"));
}

#[test]
fn project_venv_uses_one_interpreter_for_all_pip_operations() {
    let bin = temp_dir("python-outside-venv");
    write_executable(&bin, "python3", "#!/bin/sh\nexit 99\n");
    write_executable(&bin, "pip", "#!/bin/sh\nexit 99\n");
    let project = temp_dir("python-project-venv");
    fs::write(project.join("pyproject.toml"), "[project]\nname = 'demo'\n").unwrap();
    let subdir = project.join("src");
    fs::create_dir(&subdir).unwrap();
    let venv = project.join(".venv");
    fs::create_dir_all(venv.join("bin")).unwrap();
    fs::write(venv.join("pyvenv.cfg"), "home = /usr/bin\n").unwrap();
    write_executable(
        &venv.join("bin"),
        "python3",
        r#"#!/bin/sh
[ "$1" = -m ] && [ "$2" = pip ] || exit 99
shift 2
case "$1 $2" in
  'index versions') printf '%s\n' 'demo (2.0.0)' ;;
  'list --format=freeze') printf '%s\n' 'demo==1.0.0' ;;
  'list --outdated') printf '%s\n' '[{"name":"demo","version":"1.0.0","latest_version":"2.0.0"}]' ;;
  *) exit 99 ;;
esac
"#,
    );
    let list = run_allp_in(&bin, &subdir, &["list", "--from", "pip", "--json"]);
    let report: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(report["complete"], true);
    assert_eq!(report["results"][0]["version"], "1.0.0");
    for (args, suffix) in [
        (vec!["install", "demo"], "install demo"),
        (vec!["remove", "demo"], "uninstall --yes demo"),
        (vec!["upgrade"], "install --upgrade demo"),
    ] {
        let args = [args, vec!["--from", "pip", "--dry-run"]].concat();
        let output = run_allp_in(&bin, &subdir, &args);
        assert!(
            output.status.success(),
            "{} {}",
            stdout(&output),
            stderr(&output)
        );
        assert!(stdout(&output).contains(&format!(".venv/bin/python3 -m pip {suffix}")));
    }
}

#[test]
fn explicitly_selected_cargo_shows_a_missing_upgrade_helper() {
    let dir = temp_dir("cargo-upgrade-helper-missing");
    install_fake_rust(&dir, &dir.join("executed"));
    fs::remove_file(dir.join("cargo-install-update")).unwrap();
    let output = run_allp(&dir, &["upgrade", "--from", "cargo", "--dry-run"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Unavailable · upgrading installed Cargo binaries requires"));
}

#[test]
fn info_with_an_explicit_backend_prefers_a_unique_exact_package_id() {
    let dir = temp_dir("info-exact-backend");
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);
    write_executable(&dir, "dpkg-query", "#!/bin/sh\nexit 0\n");
    let result = run_allp(&dir, &["info", "git", "--from", "apt", "--json"]);
    assert!(result.status.success(), "{}", stderr(&result));
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["results"]["package_id"], "git");
}

#[test]
fn pnpm_global_maintenance_reports_an_unconfigured_global_directory() {
    let dir = temp_dir("pnpm-global-unconfigured");
    install_fake_node_up_to_date(&dir);
    write_executable(&dir, "node", "#!/bin/sh\necho v24.19.0\n");
    write_executable(
        &dir,
        "pnpm",
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 11.25.0; exit 0; fi\necho '[ERROR] ERR_PNPM_NO_GLOBAL_BIN_DIR' >&2\nexit 1\n",
    );
    let output = run_allp(
        &dir,
        &[
            "upgrade",
            "--from",
            "pnpm",
            "--target",
            "global",
            "--dry-run",
        ],
    );
    assert!(
        output.status.success(),
        "{} {}",
        stdout(&output),
        stderr(&output)
    );
    assert!(
        stdout(&output).contains("Unavailable · pnpm global package directory is not configured")
    );
    assert!(!stdout(&output).contains("pnpm update --global"));
}

#[test]
fn dev_scope_update_reports_precise_python_and_node_targets_not_generic_skips() {
    let dir = temp_dir("dev-scope-update");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    install_fake_snap(&dir, &marker, 0);
    install_fake_python(&dir, &marker);
    install_fake_node(&dir, &marker);

    let output = run_allp(
        &dir,
        &["update", "--scope", "dev", "--dry-run", "--no-color"],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("pip environment"));
    assert!(out.contains("npm project"));
    assert!(out.contains("npm global"));
    assert!(out.contains("pipx tools"));
    assert!(out.contains("uv tools"));
    assert!(out.contains("Selected for execution:"));
    assert!(!out.contains("Selected for execution: APT"));
    assert!(!out.contains("APT\n   Action"));
    assert!(!out.contains("Snap\n   Action"));
    assert!(!out.contains("Python      Skipped"));
    assert!(!out.contains("Node.js     Skipped"));
    assert!(
        !marker.exists(),
        "dry run must not execute developer updates"
    );
}

#[test]
fn root_required_install_without_confirmation_does_not_invoke_sudo() {
    let dir = temp_dir("partial-update");
    let marker = dir.join("executed");
    let sudo_marker = dir.join("sudo-called");
    install_fake_sudo_marker(&dir, &sudo_marker);
    install_fake_apt(&dir, &marker, 0, 0);

    let output = run_allp(&dir, &["install", "git", "--from", "apt", "--no-color"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        !sudo_marker.exists(),
        "install must not invoke sudo before final confirmation"
    );
    assert!(
        !marker.exists(),
        "install must not invoke native command before final confirmation"
    );
    assert!(stdout(&output).contains("Planned Operation"));
    assert!(stderr(&output).contains("confirmation required"));
}

#[test]
fn json_search_stdout_is_parseable_without_human_logs() {
    let dir = temp_dir("search-json");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let output = run_allp(&dir, &["search", "git", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stderr(&output).is_empty());
    let json: Value = serde_json::from_slice(&output.stdout).expect("search JSON should parse");
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["command"], "search");
    assert_eq!(json["results"]["effective_scope"], "apps_and_tools");
    assert!(
        json["results"]["candidates"]
            .as_array()
            .expect("candidate array")
            .len()
            <= 25
    );
}

#[test]
fn list_filter_limit_and_no_pager_are_applied() {
    let dir = temp_dir("list-filter");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let output = run_allp(
        &dir,
        &[
            "list",
            "--from",
            "apt",
            "--filter",
            "git",
            "--limit",
            "1",
            "--no-pager",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Installed Packages · APT"));
    assert!(out.contains("git"));
    assert!(!out.contains("code"));

    let inventory = run_allp(&dir, &["list", "--from", "apt", "--json"]);
    assert!(inventory.status.success());
    assert!(stdout(&inventory).contains("code"));
    assert!(!stdout(&inventory).contains("removed-fixture"));
}

#[test]
fn info_default_is_curated_full_and_raw_are_explicit() {
    let dir = temp_dir("info-output");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);

    let default = run_allp(&dir, &["info", "git", "--from", "apt", "--no-color"]);
    assert!(default.status.success(), "stderr: {}", stderr(&default));
    let default_out = stdout(&default);
    assert!(default_out.contains("Package Information"));
    assert!(default_out.contains("Homepage:"));
    assert!(!default_out.contains("Filename:"));

    let full = run_allp(
        &dir,
        &["info", "git", "--from", "apt", "--full", "--no-color"],
    );
    assert!(full.status.success(), "stderr: {}", stderr(&full));
    assert!(stdout(&full).contains("Filename:"));

    let raw = run_allp(
        &dir,
        &["info", "git", "--from", "apt", "--raw", "--no-color"],
    );
    assert!(raw.status.success(), "stderr: {}", stderr(&raw));
    let raw_out = stdout(&raw);
    assert!(raw_out.contains("Package: git"));
    assert!(raw_out.contains("Filename:"));
}

#[test]
fn search_query_is_not_executed_through_a_shell() {
    let dir = temp_dir("no-shell");
    let marker = dir.join("shell-created");
    install_fake_apt(&dir, &dir.join("marker"), 0, 0);
    let injected = format!("git; /usr/bin/touch {}", marker.display());

    let output = run_allp(&dir, &["search", &injected, "--from", "apt", "--no-color"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(
        !marker.exists(),
        "query argument was interpreted by a shell"
    );
}

#[test]
fn profile_save_show_export_and_import_round_trip_through_cli() {
    let dir = temp_dir("profile-round-trip");
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);

    let save = run_allp(&dir, &["profile", "save", "dev", "--no-color"]);
    assert!(save.status.success(), "stderr: {}", stderr(&save));
    assert!(stdout(&save).contains("Saved profile 'dev' with 2 package(s)"));

    let show = run_allp(&dir, &["profile", "show", "dev", "--no-color"]);
    assert!(show.status.success(), "stderr: {}", stderr(&show));
    assert!(stdout(&show).contains("apt:git (1.0)"));

    let exported = dir.join("dev.toml");
    let export = run_allp(
        &dir,
        &[
            "profile",
            "export",
            "dev",
            exported.to_str().expect("temporary path should be UTF-8"),
            "--no-color",
        ],
    );
    assert!(export.status.success(), "stderr: {}", stderr(&export));
    let exported_text = fs::read_to_string(&exported).expect("profile should be exported");
    assert!(exported_text.contains("name = \"dev\""));
    assert!(exported_text.contains("package = \"git\""));

    let import = run_allp(
        &dir,
        &[
            "profile",
            "import",
            exported.to_str().expect("temporary path should be UTF-8"),
            "--name",
            "imported",
            "--json",
        ],
    );
    assert!(import.status.success(), "stderr: {}", stderr(&import));
    let json: Value =
        serde_json::from_slice(&import.stdout).expect("profile import JSON should parse");
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["results"]["name"], "imported");

    let list = run_allp(&dir, &["profile", "list", "--no-color"]);
    assert!(list.status.success(), "stderr: {}", stderr(&list));
    assert!(stdout(&list).contains("dev"));
    assert!(stdout(&list).contains("imported"));
}

#[test]
fn profile_save_treats_python_without_pip_as_an_empty_inventory() {
    let dir = temp_dir("profile-python-without-pip");
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);
    install_fake_python_runtime_only(&dir);

    let save = run_allp(&dir, &["profile", "save", "dev", "--no-color"]);

    assert!(save.status.success(), "stderr: {}", stderr(&save));
    assert!(stdout(&save).contains("Saved profile 'dev' with 2 package(s)"));

    let profile = fs::read_to_string(dir.join("xdg-config/allp/profiles/dev.toml"))
        .expect("profile should be written");
    assert!(profile.contains("backend = \"apt\""));
    assert!(!profile.contains("backend = \"python\""));
}

#[test]
fn profile_save_reports_the_backend_error_when_refusing_a_partial_snapshot() {
    let dir = temp_dir("profile-list-failure");
    write_executable(
        &dir,
        "npm",
        r#"#!/bin/sh
if [ "$1" = "list" ]; then
  printf '%s\n' 'npm inventory unavailable' >&2
  exit 42
fi
exit 0
"#,
    );

    let save = run_allp(&dir, &["profile", "save", "dev", "--no-color"]);

    assert_eq!(save.status.code(), Some(8));
    let err = stderr(&save);
    assert!(err.contains("Node.js"), "unexpected error: {err}");
    assert!(
        err.contains("npm inventory unavailable"),
        "unexpected error: {err}"
    );
    assert!(!dir.join("xdg-config/allp/profiles/dev.toml").exists());

    write_executable(&dir, "npm", "#!/bin/sh\necho 'invalid npm inventory'\n");
    let invalid = run_allp(&dir, &["profile", "save", "dev"]);
    assert_eq!(invalid.status.code(), Some(8));
    assert!(stderr(&invalid).contains("valid installed-package inventory"));
    assert!(!dir.join("xdg-config/allp/profiles/dev.toml").exists());
}

#[test]
fn zypper_search_and_inventory_keep_numeric_package_names() {
    let dir = temp_dir("zypper-package-name");
    write_executable(
        &dir,
        "zypper",
        r#"#!/bin/sh
printf '%s\n' 'Loading repository data...' 'Reading installed packages...'
printf '%s\n' 'S  | Name           | Type    | Version  | Arch   | Repository'
printf '%s\n' '---+----------------+---------+----------+--------+-----------'
printf '%s\n' 'i+ | compat-tool-32 | package | 1.2.3-4  | x86_64 | Main'
"#,
    );
    let search = run_allp(
        &dir,
        &["search", "compat-tool-32", "--from", "zypper", "--json"],
    );
    assert!(search.status.success(), "stderr: {}", stderr(&search));
    assert!(stdout(&search).contains("\"package_id\": \"compat-tool-32\""));
    let list = run_allp(&dir, &["list", "--from", "zypper", "--json"]);
    assert!(list.status.success(), "stderr: {}", stderr(&list));
    let report: Value = serde_json::from_slice(&list.stdout).unwrap();
    let results = report["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["package_id"], "compat-tool-32");
    assert_eq!(results[0]["version"], "1.2.3-4");
}

#[test]
fn profile_install_dry_run_uses_declared_backend() {
    let dir = temp_dir("profile-install-dry-run");
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);
    let profile_dir = dir.join("xdg-config/allp/profiles");
    fs::create_dir_all(&profile_dir).expect("profile directory should be created");
    fs::write(
        profile_dir.join("dev.toml"),
        "version = 1\nname = \"dev\"\n\n[[packages]]\nbackend = \"apt\"\npackage = \"git\"\n",
    )
    .expect("profile should be written");

    let output = run_allp(
        &dir,
        &[
            "profile",
            "install",
            "dev",
            "--dry-run",
            "--no-interactive",
            "--no-color",
        ],
    );

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("Installing profile 'dev' (1 package(s))"));
    assert!(
        out.contains("\nAPT\n   Action: Install system package"),
        "unexpected profile plan: {out}"
    );
    assert!(out.contains("Dry run complete; no command was executed"));
    assert!(out.contains("dry run completed; no package was installed"));
    assert!(!dir.join("executed").exists());
}

#[test]
fn internal_replacement_version_is_a_subcommand_argument() {
    let dir = temp_dir("replacement-cli-version");
    let version = run_allp(&dir, &["--version", "--verbose"]);
    assert!(version.status.success());
    assert!(stdout(&version).contains("Commit:"));
    let helper = run_allp(&dir, &["internal-replace", "--version", "9.8.7"]);
    assert_eq!(helper.status.code(), Some(2));
    assert!(stderr(&helper).contains("--staged"));
}

#[test]
fn node_tool_inventory_and_removal_keep_the_native_installer() {
    let dir = temp_dir("node-tool-ownership");
    write_executable(
        &dir,
        "npm",
        "#!/bin/sh\necho '{\"dependencies\":{\"shared-tool\":{\"version\":\"1.0.0\"}}}'\n",
    );
    write_executable(
        &dir,
        "pnpm",
        "#!/bin/sh\necho '[{\"dependencies\":{\"shared-tool\":{\"version\":\"2.0.0\"}}}]'\n",
    );
    let yarn_global = dir.join("yarn-global");
    fs::create_dir_all(&yarn_global).unwrap();
    fs::write(yarn_global.join("package.json"), "{}").unwrap();
    write_executable(
        &dir,
        "yarn",
        &format!(
            "#!/bin/sh\ncase \"$1\" in\n --version) echo '1.22.22' ;;\n global) printf '%s\\n' '{}' ;;\n list) printf '%s\\n' '{{\"type\":\"tree\",\"data\":{{\"trees\":[{{\"name\":\"@example/tool@3.0.0\"}}]}}}}' ;;\nesac\n",
            yarn_global.display()
        ),
    );
    let inventory = run_allp(&dir, &["list", "--from", "node", "--json"]);
    assert!(inventory.status.success(), "{}", stderr(&inventory));
    let report: Value = serde_json::from_slice(&inventory.stdout).unwrap();
    let rows = report["results"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows
        .iter()
        .any(|row| row["installer"] == "yarn" && row["package_id"] == "@example/tool"));

    let ambiguous = run_allp(
        &dir,
        &["remove", "shared-tool", "--dry-run", "--no-interactive"],
    );
    assert_eq!(ambiguous.status.code(), Some(4));
    assert!(stderr(&ambiguous).contains("allp remove shared-tool --from pnpm"));
    assert!(stderr(&ambiguous).contains("allp remove shared-tool --from npm"));

    let removal = run_allp(
        &dir,
        &["remove", "shared-tool", "--from", "pnpm", "--dry-run"],
    );
    assert!(removal.status.success(), "{}", stderr(&removal));
    assert!(stdout(&removal).contains("pnpm remove --global shared-tool"));
    let yarn = run_allp(
        &dir,
        &["remove", "@example/tool", "--from", "yarn", "--dry-run"],
    );
    assert!(yarn.status.success(), "{}", stderr(&yarn));
    assert!(stdout(&yarn).contains("yarn global remove @example/tool"));
}

#[test]
fn python_tools_are_listed_and_removed_by_their_installer() {
    let dir = temp_dir("python-tool-ownership");
    install_fake_python(&dir, &dir.join("executed"));
    let list = run_allp(&dir, &["list", "--from", "uv", "--json"]);
    assert!(list.status.success(), "{}", stderr(&list));
    let report: Value = serde_json::from_slice(&list.stdout).unwrap();
    let rows = report["results"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["installer"], "uv");
    assert_eq!(rows[0]["package_id"], "ruff");
    for (package, installer, command) in [
        ("black", "pipx", "pipx uninstall black"),
        ("ruff", "uv", "uv tool uninstall ruff"),
    ] {
        let removal = run_allp(&dir, &["remove", package, "--from", installer, "--dry-run"]);
        assert!(removal.status.success(), "{}", stderr(&removal));
        assert!(stdout(&removal).contains(command));
    }
    let save = run_allp(&dir, &["profile", "save", "python-tools"]);
    assert!(save.status.success(), "{}", stderr(&save));
    let profile =
        fs::read_to_string(dir.join("xdg-config/allp/profiles/python-tools.toml")).unwrap();
    assert!(profile.contains("installer = \"uv\""));
    assert!(profile.contains("installer = \"pipx\""));
    assert!(!dir.join("executed").exists());
}

#[test]
fn profile_round_trips_both_flatpak_installations_of_one_application() {
    let dir = temp_dir("profile-flatpak-scopes");
    write_executable(
        &dir,
        "flatpak",
        r#"#!/bin/sh
case "$1" in
  remotes) printf 'flathub\thttps://flathub.org/repo/\n' ;;
  search) printf 'org.example.App\tExample\tAn app\t1.0\tstable\tflathub\n' ;;
  list)
    printf 'org.example.App\tExample\t1.0\tstable\tflathub\tuser\n'
    printf 'org.example.App\tExample\t1.0\tstable\tflathub\tsystem\n' ;;
  install) exit 42 ;;
esac
"#,
    );

    let save = run_allp(&dir, &["profile", "save", "apps"]);
    assert!(save.status.success(), "stderr: {}", stderr(&save));
    let profile = fs::read_to_string(dir.join("xdg-config/allp/profiles/apps.toml")).unwrap();
    assert!(profile.contains("scope = \"user\""));
    assert!(profile.contains("scope = \"system\""));
    assert_eq!(profile.matches("branch = \"stable\"").count(), 2);

    let replay = run_allp(
        &dir,
        &[
            "profile",
            "install",
            "apps",
            "--dry-run",
            "--no-interactive",
        ],
    );
    assert!(replay.status.success(), "stderr: {}", stderr(&replay));
    let replay = stdout(&replay);
    assert!(replay.contains("flatpak install --user -- flathub org.example.App//stable"));
    assert!(replay.contains("flatpak install --system -- flathub org.example.App//stable"));

    let direct = run_allp(
        &dir,
        &[
            "install",
            "org.example.App",
            "--from",
            "flatpak",
            "--dry-run",
        ],
    );
    assert!(direct.status.success(), "stderr: {}", stderr(&direct));
    assert!(stdout(&direct).contains("flatpak install --user"));
}

#[test]
fn profile_install_rejects_missing_backends_before_any_package_runs() {
    let dir = temp_dir("profile-missing-backend");
    let marker = dir.join("executed");
    install_fake_apt(&dir, &marker, 0, 0);
    let profile_dir = dir.join("xdg-config/allp/profiles");
    fs::create_dir_all(&profile_dir).expect("profile directory should be created");
    fs::write(
        profile_dir.join("mixed.toml"),
        "version = 1\nname = \"mixed\"\n\n[[packages]]\nbackend = \"apt\"\npackage = \"git\"\n\n[[packages]]\nbackend = \"flatpak\"\npackage = \"org.mozilla.firefox\"\n",
    )
    .expect("profile should be written");

    let output = run_allp(
        &dir,
        &["profile", "install", "mixed", "--yes", "--no-color"],
    );

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("flatpak (not detected)"));
    assert!(stderr(&output).contains("no packages were installed"));
    assert!(
        !marker.exists(),
        "APT must not run before backend preflight"
    );
}

#[test]
fn npm_project_check_failure_preserves_global_results_and_is_shown_before_execution() {
    let dir = temp_dir("npm-independent-checks");
    install_fake_apt(&dir, &dir.join("executed"), 0, 0);
    let project = temp_dir("npm-failing-project");
    fs::write(project.join("package.json"), "{}").unwrap();
    write_executable(
        &dir,
        "npm",
        r#"#!/bin/sh
if [ "$1" = --version ]; then echo 11.0.0; exit 0; fi
if [ "$1" = outdated ]; then
 if [ "$2" = --global ]; then echo '{}'; exit 0; fi
 echo '{"error":{"code":"ENOTFOUND","summary":"registry unavailable"}}'
 exit 1
fi
exit 42
"#,
    );
    let output = run_allp_in(&dir, &project, &["upgrade", "--dry-run", "--no-color"]);
    assert_eq!(output.status.code(), Some(8), "{}", stdout(&output));
    let out = stdout(&output);
    assert!(out.find("Checks needing attention").unwrap() < out.find("Planned Operation").unwrap());
    assert!(out
        .lines()
        .any(|line| line.contains("npm project") && line.contains("Check failed")));
    assert!(out
        .lines()
        .any(|line| line.contains("npm global") && line.contains("Up to date")));
    assert!(out.contains(&format!("Project: {}", project.display())));
    assert!(out.contains("--target project --dry-run"));
    assert!(out.contains("preview is incomplete"));
    assert!(!dir.join("executed").exists());

    let json_output = run_allp_in(&dir, &project, &["upgrade", "--dry-run", "--json"]);
    assert_eq!(json_output.status.code(), Some(8));
    let json: Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(json["complete"], false);
    let rows = json["results"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["backend_name"] == "npm project"
        && r["status"] == "failed"
        && r["command"].is_null()));
    assert!(rows
        .iter()
        .any(|r| r["backend_name"] == "npm global" && r["status"] == "up_to_date"));
    assert!(!String::from_utf8_lossy(&json_output.stdout).contains("Checking targets"));
}

#[test]
fn snap_dns_failure_explains_recovery_without_replaying_refresh() {
    for tui in [false, true] {
        let dir = temp_dir("snap-dns-summary");
        let marker = dir.join("snap-refresh-count");
        install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
        write_executable(
            &dir,
            "snap",
            &format!(
                r#"#!/bin/sh
case "$1" in
 version) printf 'snap 2.78\nsnapd 2.78\n' ;;
 refresh)
   echo refresh >> '{}'
   printf '%s\n' '{}' >&2
   exit 1 ;;
esac
"#,
                marker.display(),
                include_str!("fixtures/snap/refresh-dns-error.stderr").trim()
            ),
        );
        let args = ["upgrade", "--from", "snap", "--yes", "--no-color"];
        let output = if tui {
            run_allp_pty_with_tui(&dir, &args, "")
        } else {
            run_allp(&dir, &args)
        };
        let out = stdout(&output);
        assert_eq!(output.status.code(), Some(8), "{out}");
        assert!(out.contains("Snap Store DNS lookup failed"), "{out}");
        assert!(out.contains("resolvectl query api.snapcraft.io"), "{out}");
        assert!(out.contains("VPN"), "{out}");
        assert!(out.contains("snap tasks <change-id>"), "{out}");
        assert!(out.contains("server misbehaving"), "{out}");
        assert_eq!(fs::read_to_string(marker).unwrap(), "refresh\n");
    }
}

#[test]
fn snap_store_failure_summary_names_connectivity_and_a_read_only_check() {
    let dir = temp_dir("snap-store-summary");
    write_executable(
        &dir,
        "snap",
        r#"#!/bin/sh
case "$1" in
 version) printf 'snap 2.0\nsnapd 2.0\n' ;;
 refresh) echo 'error: unable to contact snap store' >&2; exit 1 ;;
esac
"#,
    );
    install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
    let output = run_allp(
        &dir,
        &[
            "upgrade",
            "--from",
            "snap",
            "--yes",
            "--no-tui",
            "--no-color",
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(8),
        "{} {}",
        stdout(&output),
        stderr(&output)
    );
    let out = stdout(&output);
    assert!(
        out.lines().any(|line| line.contains("Snap")
            && line.contains("Failed")
            && line.contains("Cannot reach Snap Store")),
        "{out}"
    );
    assert!(out.contains("Check connectivity: snap debug connectivity"));
    assert!(out.contains("Outcome: needs attention"));
    assert!(out.contains("Results: 1 failed"));
    assert!(!out.contains("0 completed"));
    assert!(!out.contains("0 updated"));
}

#[test]
fn snap_refresh_http_timeout_keeps_native_evidence_in_classic_and_tui_summaries() {
    for tui in [false, true] {
        let dir = temp_dir("snap-http-timeout");
        install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
        write_executable(
            &dir,
            "snap",
            &format!(
                r#"#!/bin/sh
case "$1" in
 version) printf 'snap 2.78\nsnapd 2.78\n' ;;
 refresh) printf '%s\n' '{}' >&2; exit 1 ;;
esac
"#,
                include_str!("fixtures/snap/refresh-http-408.stderr")
            ),
        );
        let output = if tui {
            run_allp_pty_with_tui(&dir, &["upgrade", "--from", "snap", "--yes"], "")
        } else {
            run_allp(
                &dir,
                &[
                    "upgrade",
                    "--from",
                    "snap",
                    "--yes",
                    "--no-tui",
                    "--no-color",
                ],
            )
        };
        let out = stdout(&output);
        assert_eq!(output.status.code(), Some(8), "{out}");
        assert!(
            out.contains("Snap Store request timed out (HTTP 408)"),
            "{out}"
        );
        assert!(
            out.contains("https://api.snapcraft.io/v2/snaps/refresh"),
            "{out}"
        );
        assert!(
            out.contains("Read-only refresh check: snap refresh --list"),
            "{out}"
        );
        assert!(!out.contains("native command exited with status"), "{out}");
    }
}

#[test]
fn snap_install_and_remove_failures_are_failed_not_busy_and_keep_both_streams() {
    for operation in ["install", "remove"] {
        let dir = temp_dir("snap-operation-failure");
        install_fake_sudo_marker(&dir, &dir.join("sudo-called"));
        write_executable(
            &dir,
            "snap",
            r#"#!/bin/sh
case "$1" in
 version) printf 'snap 2.78\nsnapd 2.78\n' ;;
 find) printf 'Name Version Publisher Notes Summary\nexample 1.0 canonical** - example application\n' ;;
 info) printf 'name: example\nconfinement: strict\nchannels:\n  latest/stable: 1.0 2026-11-12 (1) 20kB strict\n' ;;
 list)
   if [ -n "$2" ]; then echo 'error: no matching snaps installed' >&2; exit 1; fi
   printf 'Name Version Rev Tracking Publisher Notes\nexample 1.0 1 latest/stable canonical** -\n' ;;
 install|remove) printf 'transaction could not complete\n' >&2; printf 'backend diagnostic from stdout\n'; exit 1 ;;
esac
"#,
        );
        let output = run_allp(
            &dir,
            &[
                operation,
                "example",
                "--from",
                "snap",
                "--yes",
                "--no-color",
            ],
        );
        let out = format!("{}\n{}", stdout(&output), stderr(&output));
        assert_eq!(output.status.code(), Some(7), "{out}");
        assert!(out.contains("Failed"), "{out}");
        assert!(!out.contains("Busy"), "{out}");
        assert!(out.contains("transaction could not complete"), "{out}");
        assert!(out.contains("backend diagnostic from stdout"), "{out}");
    }
}

#[test]
fn a_manager_with_only_unavailable_targets_has_a_visible_reason() {
    let dir = temp_dir("visible-unavailable-manager");
    install_fake_node_up_to_date(&dir);
    write_executable(&dir, "cargo", "#!/bin/sh\necho 'cargo 1.90.0'\n");
    let output = run_allp(&dir, &["upgrade", "--dry-run", "--no-color"]);
    assert!(
        output.status.success(),
        "{} {}",
        stdout(&output),
        stderr(&output)
    );
    let out = stdout(&output);
    assert!(
        out.lines().any(|line| line.contains("Rust / Cargo")
            && line.contains("Unavailable")
            && line.contains("cargo-update")),
        "{out}"
    );
    assert!(!out.contains("pnpm CLI"));
    assert!(!out.contains("Yarn CLI"));
    assert!(out.contains("optional unavailable targets hidden"));
}

#[test]
fn go_pins_the_resolved_module_version_but_installs_the_full_tool_path() {
    let dir = temp_dir("go-cli");
    write_executable(
        &dir,
        "go",
        r#"#!/bin/sh
case "$*" in
  "list -m -json -mod=readonly example.org/tools/cmd/demo@latest"|"list -m -json -mod=readonly example.org/tools/cmd@latest")
    echo "404 Not Found" >&2
    exit 1 ;;
  "list -m -json -mod=readonly example.org/tools@latest")
    test "$GOWORK" = off || exit 1
    echo '{"Path":"example.org/tools","Version":"v1.2.3"}' ;;
  *) echo "$*" > "$XDG_STATE_HOME.unexpected"; exit 1 ;;
esac
"#,
    );
    let out = run_allp(
        &dir,
        &[
            "install",
            "example.org/tools/cmd/demo",
            "--from",
            "golang",
            "--dry-run",
            "--json",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let plan: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(plan["backend_id"], "go");
    assert!(plan["native_command"]
        .as_str()
        .unwrap()
        .ends_with("go install example.org/tools/cmd/demo@v1.2.3"));
    let info = run_allp(
        &dir,
        &[
            "info",
            "example.org/tools/cmd/demo",
            "--from",
            "go",
            "--json",
        ],
    );
    assert!(info.status.success(), "{}", stderr(&info));
    let metadata: Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(metadata["results"]["version"], "v1.2.3");
    assert!(metadata["results"]["installed"].is_null());
    let out = run_allp(&dir, &["search", "pycharm", "--scope", "dev", "--json"]);
    assert!(out.status.success());
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["results"]["candidates"], serde_json::json!([]));
    assert!(!dir.join("xdg-state.unexpected").exists());
}

#[test]
fn go_refuses_mismatched_metadata_and_reports_proxy_failures() {
    let dir = temp_dir("go-bad-module");
    for body in [
        r#"echo '{"Path":"other.org/wrong","Version":"v1.2.3"}'"#,
        r#"echo '{"Path":"example.org/tool","Version":"v1.2.3 --bad"}'"#,
        "echo 'connection timed out' >&2; exit 1",
    ] {
        write_executable(&dir, "go", &format!("#!/bin/sh\n{body}\n"));
        let out = run_allp(
            &dir,
            &["install", "example.org/tool", "--from", "go", "--dry-run"],
        );
        assert_eq!(out.status.code(), Some(8), "{}", stderr(&out));
        assert!(!stdout(&out).contains("go install"));
    }
}

#[test]
fn composer_only_manages_direct_global_packages() {
    let dir = temp_dir("composer-cli");
    write_executable(
        &dir,
        "composer",
        r#"#!/bin/sh
test "$COMPOSER" = composer.json || exit 1
case "$*" in
  "--no-plugins --no-scripts --no-interaction global search --format=json -- vendor/tool")
    echo '[{"name":"vendor/tool","description":"CLI"}]' ;;
  "--no-plugins --no-scripts --no-interaction global show --format=json --direct")
    echo '{"installed":[{"name":"vendor/tool","version":"1.2.3","description":"CLI"}]}' ;;
  "--no-plugins --no-scripts --no-interaction global show --format=json --all -- vendor/tool")
    echo '{"name":"vendor/tool","description":"CLI","versions":["1.2.3"]}' ;;
  *) echo "$*" > "$XDG_STATE_HOME.unexpected"; exit 1 ;;
esac
"#,
    );
    for (args, expected) in [
        (
            vec!["install", "vendor/tool", "--from", "composer", "--dry-run"],
            "global require -- vendor/tool",
        ),
        (
            vec!["remove", "vendor/tool", "--from", "php", "--dry-run"],
            "global remove -- vendor/tool",
        ),
        (
            vec!["upgrade", "--from", "composer", "--dry-run"],
            "global update",
        ),
        (
            vec!["info", "vendor/tool", "--from", "php", "--full"],
            "1.2.3",
        ),
        (vec!["list", "--from", "php"], "vendor/tool"),
    ] {
        let out = run_allp(&dir, &args);
        assert!(out.status.success(), "{args:?} {}", stderr(&out));
        assert!(stdout(&out).contains(expected), "{args:?} {}", stdout(&out));
    }
    let out = run_allp(
        &dir,
        &["info", "vendor/tool", "--from", "packagist", "--json"],
    );
    let info: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(info["results"]["version"], "1.2.3");
    assert_eq!(info["results"]["installed"], true);
    for args in [
        vec!["upgrade", "--dry-run"],
        vec![
            "upgrade",
            "--from",
            "composer",
            "--target",
            "project",
            "--dry-run",
        ],
    ] {
        let out = run_allp(&dir, &args);
        assert!(!stdout(&out).contains("global update"));
    }
    let out = run_allp(&dir, &["upgrade", "--target", "global", "--dry-run"]);
    assert!(stdout(&out).contains("global update"), "{}", stdout(&out));
    assert!(!dir.join("xdg-state.unexpected").exists());
}

#[test]
fn composer_missing_global_manifest_is_empty_but_unknown_output_is_incomplete() {
    let dir = temp_dir("composer-empty");
    for (body, complete) in [
        (
            "echo 'Composer could not find a composer.json file in /home/test' >&2; exit 1",
            true,
        ),
        ("echo '[]'", true),
        ("echo 'bad output'", false),
        ("echo 'permission denied' >&2; exit 1", false),
    ] {
        write_executable(&dir, "composer", &format!("#!/bin/sh\n{body}\n"));
        let out = run_allp(&dir, &["list", "--from", "composer", "--json"]);
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["complete"], complete, "{report}");
    }
}

#[test]
fn composer_fuzzy_matches_and_app_only_searches_never_install_php_packages() {
    let dir = temp_dir("composer-search");
    write_executable(
        &dir,
        "composer",
        r#"#!/bin/sh
case "$*" in
  *"global search --format=json -- demo")
    echo '[{"name":"vendor/demo","description":"Demo tool"}]' ;;
  *) echo "$*" > "$XDG_STATE_HOME.unexpected"; exit 1 ;;
esac
"#,
    );
    let out = run_allp(
        &dir,
        &[
            "install",
            "demo",
            "--from",
            "composer",
            "--no-interactive",
            "--dry-run",
        ],
    );
    assert!(!out.status.success());
    assert!(!stdout(&out).contains("global require"));
    let out = run_allp(&dir, &["search", "demo", "--scope", "dev", "--json"]);
    let data: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(data["results"]["candidates"][0]["domain"], "php");
    let out = run_allp(&dir, &["search", "git", "--scope", "apps", "--json"]);
    assert!(!stdout(&out).contains("vendor/demo"));
    assert!(!dir.join("xdg-state.unexpected").exists());
}

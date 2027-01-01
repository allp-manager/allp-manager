"""Linux PTY regression checks for the embedded JS UI. No npm/pip dependencies."""
import fcntl
import os
import pty
import re
import select
import shutil
import signal
import struct
import sys
import tempfile
import termios
import time
from pathlib import Path


class Terminal:
    def __init__(self, directory, *args):
        self.pid, self.fd = pty.fork()
        if not self.pid:
            os.environ.pop("NO_COLOR", None)
            os.environ.update(
                TERM="xterm-256color", PATH=str(directory), HOME=str(directory),
                ALLP_DISABLE_STANDARD_PATHS="1", ALLP_SELF_UPDATE_TEST_OFFLINE="1",
                XDG_CONFIG_HOME=str(directory), XDG_STATE_HOME=str(directory),
                XDG_CACHE_HOME=str(directory), ALLP_SNAPD_SOCKET=str(directory / "missing"),
            )
            if (directory / "sudo").is_file():
                os.environ["ALLP_TEST_SUDO_EXECUTABLE"] = str(directory / "sudo")
            os.execv(sys.argv[1], [sys.argv[1], *args])
        self.pending = b""

    def read(self, until):
        limit = time.monotonic() + 10
        while until not in self.pending:
            assert time.monotonic() < limit, self.pending[-2048:]
            if select.select([self.fd], [], [], 0.2)[0]:
                try:
                    data = os.read(self.fd, 65536)
                except OSError as err:
                    raise AssertionError(self.pending[-2048:]) from err
                assert data, self.pending[-2048:]
                self.pending += data
        before, _, self.pending = self.pending.partition(until)
        return before

    def send(self, key):
        os.write(self.fd, key)

    def frame(self, key=b"", end=b"Esc cancel"):
        if key:
            self.send(key)
        raw = self.read(end)
        assert b"\x1b[?1049" not in raw, "unexpected fullscreen switch"
        return re.sub(rb"\x1b\[[\d;?]*[A-Za-z]", b"", raw).decode()

    def finish(self, key, end):
        result = self.frame(key, end)
        assert termios.tcgetattr(self.fd)[3] & termios.ICANON, "TTY was left in raw mode"
        return result

    def close(self):
        try:
            if not os.waitpid(self.pid, os.WNOHANG)[0]:
                os.killpg(self.pid, signal.SIGKILL)
                os.waitpid(self.pid, 0)
        finally:
            os.close(self.fd)


def executable(path, script):
    path.write_text("#!/bin/sh\n" + script)
    path.chmod(0o755)


def test_install(directory):
    # Two system managers are available. Only APT should receive a search.
    tty = Terminal(directory, "install", "git", "--dry-run")
    try:
        assert "Where should Allp search?" in tty.frame()
        assert "No such result" in tty.frame(b"8")
        assert "No such result" in tty.frame(b"\r")
        back = b"Esc back"
        assert "2 selected" in tty.frame(b"\r", back)
        assert "0 selected" in tty.frame(b"a", back)
        assert "Select at least one" in tty.frame(b"\r", back)
        tty.frame(b"\x1b[H", back)
        assert "1 selected" in tty.frame(b" ", back)
        results = tty.frame(b"\r")
        assert "Select a package" in results and "git-cola" in results, results
        assert not (directory / "dnf-search").exists()
        assert "No such result" in tty.frame(b"9")
        assert "No such result" in tty.frame(b"\r")
        for key in b"/cola":
            tty.frame(bytes([key]), b"Esc clear")
        filtered = tty.frame(b"\r", b"Esc clear")
        assert "git-cola" in filtered and "[1] git " not in filtered
        assert "[1] git " in tty.frame(b"\x1b")
        output = tty.finish(b"\r", b"Dry run complete")
        assert "apt-get" in output and "install -- git" in output, output
    finally:
        tty.close()


def test_developer_sources(directory):
    executable(directory / "go", """
case "$*" in
    "list -m -json -mod=readonly example.org/tool@latest")
        echo '{"Path":"example.org/tool","Version":"v1.2.3"}' ;;
    *) echo "$*" >> "$HOME/executed"; exit 1 ;;
esac
""")
    executable(directory / "composer", 'echo "$*" >> "$HOME/executed"; exit 1')
    tty = Terminal(directory, "install", "example.org/tool", "--dry-run")
    try:
        assert "Where should Allp search?" in tty.frame()
        tty.frame(b"\x1b[B")
        back = b"Esc back"
        sources = tty.frame(b"\r", back)
        assert "Go / Modules" in sources and "PHP / Composer" in sources, sources
        assert "2 selected" in sources, sources
        tty.frame(b"\x1b[F", back)
        assert "1 selected" in tty.frame(b" ", back)
        results = tty.frame(b"\r")
        assert "example.org/tool" in results, results
        output = tty.finish(b"\r", b"Dry run complete")
        assert "go install example.org/tool@v1.2.3" in output, output
        assert not (directory / "executed").exists()
    finally:
        tty.close()


def test_update(directory):
    tty = Terminal(directory, "update", "--skip-self-update", "--dry-run", "--no-color")
    try:
        first = tty.frame()
        assert "Choose actions to update" in first and "2 selected" in first, first
        assert "1 selected" in tty.frame(b" ")
        output = tty.finish(b"\r", b"0 commands executed")
        assert "makecache" in output and "apt-get" not in output, output
    finally:
        tty.close()


def test_upgrade(directory):
    tty = Terminal(directory, "upgrade", "--from", "apt", "--dry-run")
    try:
        scan = tty.frame()
        assert "2 selected" in scan and "Sources checked" in scan, scan
        assert "DRY RUN" in scan and "Progress: [" not in scan
        assert "0 selected" in tty.frame(b" ")  # Upgrade depends on the refresh.
        tty.frame(b"\x1b[B")
        assert "2 selected" in tty.frame(b" ")
        assert "1 selected" in tty.frame(b" ")
        output = tty.finish(b"\r", b"0 commands executed")
        assert "apt-get" in output and " update" in output and " upgrade " not in output, output
        assert "Upgrade Summary" in output and "1 planned" in output
        assert "Progress: [" not in output and "Phase 6" not in output
    finally:
        tty.close()


def test_browsers(directory):
    tty = Terminal(directory, "search", "git", "--from", "apt")
    try:
        results = tty.frame(end=b"Esc close")
        assert "Search results" in results and "git-cola" in results, results
        tty.frame(b"j", b"Esc close")
        details = tty.finish(b"\r", b"Search Summary")
        assert "git-cola" in details, details
    finally:
        tty.close()
    executable(directory / "dpkg-query", "printf 'installed\\tgit\\t1.0\\ninstalled\\tgit-cola\\t2.0\\n'\n")
    tty = Terminal(directory, "list", "--from", "apt")
    try:
        assert "git-cola" in tty.frame(end=b"Esc close")
        assert "git-cola" not in tty.finish(b"\r", b"1.0")
    finally:
        tty.close()
    tty = Terminal(directory, "list", "--from", "apt", "--no-pager")
    try:
        assert b"\x1b[?25l" not in tty.read(b"git-cola")
    finally:
        tty.close()
    executable(directory / "dpkg-query", "exit 0\n")


def test_profile(directory):
    profiles = directory / "allp" / "profiles"
    profiles.mkdir(parents=True, exist_ok=True)
    saved = profiles / "mixed.toml"
    data = """version = 1
name = "mixed"
[[packages]]
backend = "apt"
package = "git"
[[packages]]
backend = "flatpak"
package = "org.example.App"
"""
    saved.write_text(data)
    tty = Terminal(directory, "profile", "list")
    try:
        assert "mixed" in tty.frame(end=b"Esc close")
        assert "org.example.App" in tty.frame(b"\r", b"Esc close")
        tty.finish(b"\r", b"apt:git")
    finally:
        tty.close()
    tty = Terminal(directory, "profile", "install", "mixed", "--dry-run")
    try:
        assert "2 selected" in tty.frame()
        tty.frame(b"j")
        assert "1 selected" in tty.frame(b" ")
        result = tty.finish(b"\r", b"no package was installed")
        assert "install -- git" in result and "org.example.App" not in result, result
        assert saved.read_text() == data
    finally:
        tty.close()
    tty = Terminal(directory, "profile", "install", "mixed", "--without", "flatpak")
    try:
        results = tty.frame()
        assert "1 selected" in results and "org.example.App" not in results
        tty.finish(b"q", b"operation cancelled")
    finally:
        tty.close()


def test_drivers(directory):
    executable(directory / "ubuntu-drivers", """
case "$1" in
    devices) echo '== /sys/devices/test ==
model : Example GPU
driver : gpu-1 - distro free recommended
driver : gpu-2 - third-party free' ;;
    list) echo 'gpu-1'; echo 'gpu-2' ;;
    install) echo "$*" >> "$HOME/executed" ;;
esac
""")
    for command, arg, row, detail in [
        ("driver", "devices", "Example GPU", "/sys/devices/test"),
        ("drivers", "list", "gpu-2", "Example GPU"),
    ]:
        tty = Terminal(directory, command, arg)
        try:
            assert row in tty.frame(end=b"Esc close")
            tty.finish(b"\r", detail.encode())
        finally:
            tty.close()
    tty = Terminal(directory, "drivers", "install", "--dry-run")
    try:
        result = tty.frame()
        assert "1 selected" in result and "recommended" in result, result
        assert "0 selected" in tty.frame(b" ")
        assert "Select at least one package" in tty.frame(b"\r")
        tty.frame(b"j")
        assert "1 selected" in tty.frame(b" ")
        result = tty.finish(b"\r", b"Driver dry run complete")
        assert "install gpu-2" in result and "install gpu-1" not in result, result
    finally:
        tty.close()
    for args in [("--yes",), ("--no-tui",), ("--no-interactive",), ("gpu-2",)]:
        tty = Terminal(directory, "drivers", "install", "--dry-run", *args)
        try:
            result = tty.read(b"Driver dry run complete")
            assert b"\x1b[?25l" not in result
            assert (b"install gpu-2" in result) == (args == ("gpu-2",)), result
        finally:
            tty.close()
    tty = Terminal(directory, "drivers", "install")
    try:
        tty.frame()
        tty.finish(b"\r", b"Install driver(s) gpu-1?")
        tty.finish(b"n\r", b"0 commands executed")
    finally:
        tty.close()


def test_cancel_and_classic(directory):
    tty = Terminal(directory, "search", "git")
    try:
        tty.frame()
        tty.frame(b"\r", b"Esc back")
        assert "Where should Allp search?" in tty.frame(b"\x1b")
        tty.finish(b"\x03", b"operation cancelled")
    finally:
        tty.close()
    for args in [("--no-tui",), ()]:
        if not args:
            (directory / "node").unlink()
        tty = Terminal(directory, "search", "git", *args)
        try:
            assert b"\x1b[?25l" not in tty.read(b"Choose a search scope")
            tty.finish(b"0\r", b"operation cancelled")
        finally:
            tty.close()


def test_package_progress(directory):
    # Exercise the actual runner, with no real package manager or sudo call.
    executable(directory / "sudo", """
echo 'waiting for authentication' >&2
/bin/sleep 0.3
[ "$1" = "--" ] || exit 2
shift
exec "$@"
""")
    executable(directory / "apt-get", """
echo 'fetching git'
/bin/sleep 0.3
echo 'download 42%'
/bin/sleep 0.25
printf 'native question? '
read answer
[ "$answer" = "yes" ] || exit 3
echo 'setting up git'
""")
    for answer in (b"yes\r", b"no\r"):
        tty = Terminal(directory, "install", "git", "--from", "apt", "--yes")
        try:
            assert "Select a package" in tty.frame()
            before = tty.frame(b"\r", b"fetching git")
            assert "waiting for authentication" in before and "Progress: [" not in before, before
            running = tty.frame(end=b"native question? ")
            assert "Installing git" in running and "Progress: [ 42%]" in running, running
            assert "Progress: [ -- ]" in running, running
            time.sleep(0.35)  # Let at least one tick arrive during the native prompt.
            after = tty.frame(answer, b"completed successfully" if answer == b"yes\r" else b"finished in")
            assert "Progress: [" not in after.split(answer.strip().decode())[0], after
            assert ("Progress: [100%]" in after) == (answer == b"yes\r"), after
        finally:
            tty.close()


def test_upgrade_footer(directory):
    executable(directory / "sudo", """
if [ "$1" = "-n" ]; then shift; fi
if [ "$1" = "-v" ]; then exit 0; fi
[ "$1" = "--" ] || exit 2
shift
exec "$@"
""")
    executable(directory / "apt-get", """
case "$*" in
    *upgrade*) echo 'upgrade is running'; echo 'download 38%'; /bin/sleep 1.25 ;;
    *update*) echo 'checking metadata'; /bin/sleep 0.25 ;;
esac
""")
    tty = Terminal(directory, "upgrade", "--from", "apt", "--yes")
    try:
        def resize(columns, lines):
            fcntl.ioctl(tty.fd, termios.TIOCSWINSZ, struct.pack("HHHH", lines, columns, 0, 0))

        def bar_at_width(width):
            # Cursor returns to the beginning of the two-row footer. A queued
            # frame may still have the previous size immediately after SIGWINCH.
            for _ in range(8):
                frame = tty.frame(end=b"\x1b[1A")
                bar = frame.rstrip("\r").split("\n")[-1]
                if len(bar) == width - 1:
                    assert set(bar) <= {"█", "░"}, bar
                    assert bar.count("█") == (width - 1) * 69 // 100, bar
                    return
            raise AssertionError("footer did not resize")

        resize(104, 28)
        start = tty.read(b"upgrade is running")
        assert b"\x1b[999B" in start and b"\x1b[?1049" not in start
        tty.read(b"Progress: [ 69%]")
        bar_at_width(104)
        resize(56, 16)
        bar_at_width(56)
        resize(120, 34)
        bar_at_width(120)
        tty.read(b"Upgrade Summary")
        assert "Progress: [" not in tty.frame(end=b"Finished")
    finally:
        tty.close()


with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    (root / "node").symlink_to(shutil.which("node"))
    executable(root / "apt-get", 'echo "$*" >> "$HOME/executed"\n')
    executable(root / "dpkg-query", "exit 0\n")
    executable(root / "apt-cache", """
case "$1" in
    search) echo 'git - fast version control'; echo 'git-cola - graphical git client' ;;
    policy) echo '  Candidate: 1.0' ;;
    show) echo 'Package: git'; echo 'Version: 1.0' ;;
esac
""")
    executable(root / "dnf", """
case "$*" in
    *search*) echo "$*" > "$HOME/dnf-search" ;;
    *makecache*|*upgrade*) echo "$*" >> "$HOME/executed" ;;
esac
""")
    with tempfile.TemporaryDirectory() as dev:
        developer = Path(dev)
        (developer / "node").symlink_to(shutil.which("node"))
        test_developer_sources(developer)
    test_install(root)
    test_update(root)
    test_upgrade(root)
    test_browsers(root)
    test_profile(root)
    test_drivers(root)
    test_cancel_and_classic(root)
    assert not (root / "executed").exists()
    (root / "node").symlink_to(shutil.which("node"))
    test_package_progress(root)
    test_upgrade_footer(root)

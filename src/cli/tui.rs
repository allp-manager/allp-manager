use crate::{
    domain::{ExecutionPlan, OperationStatus, RuntimePrivilegeContext},
    execution::{ExecutionObserver, ProcessEvent, ProcessOutputStream},
};
use std::{
    env,
    io::{self, Write},
    sync::mpsc::{Receiver, TryRecvError},
    time::Duration,
};

use unicode_width::UnicodeWidthChar;

const DEFAULT_WIDTH: usize = 80;
const MIN_WIDTH: usize = 20;
const MAX_WIDTH: usize = 240;
const MAX_PENDING_OUTPUT: usize = 64 * 1024;

/// A bottom-aligned footer in the normal terminal buffer. The cursor stays
/// at its start so a resize can reflow both rows without leaving fragments.
/// No alternate screen, scroll margins or input mode changes are needed.
pub struct MaintenanceTui {
    total: usize,
    completed: usize,
    active: Option<ActiveOperation>,
    color: bool,
    footer_rows: usize,
    screen_height: usize,
    stdout_pending: String,
    stderr_pending: String,
    native_partial_visible: bool,
    io_failed: bool,
    single_package: bool,
    awaiting_stdout: bool,
}

struct ActiveOperation {
    backend_name: String,
    action: String,
    elapsed: Duration,
    percent: Option<u8>,
    task: Option<String>,
    task_updates: Option<Receiver<Option<String>>>,
}

impl MaintenanceTui {
    pub fn new(operation: &str, total: usize, color: bool) -> Self {
        let mut tui = Self {
            total: total.max(1),
            completed: 0,
            active: None,
            color,
            footer_rows: 0,
            screen_height: 0,
            stdout_pending: String::new(),
            stderr_pending: String::new(),
            native_partial_visible: false,
            io_failed: false,
            single_package: matches!(operation, "install" | "remove"),
            awaiting_stdout: false,
        };
        if !tui.single_package {
            tui.draw_footer();
        }
        tui
    }

    pub fn start_operation(
        &mut self,
        _index: usize,
        total: usize,
        plan: &ExecutionPlan,
        privilege_context: &RuntimePrivilegeContext,
        task_updates: Option<Receiver<Option<String>>>,
    ) {
        self.total = total.max(1);
        self.flush_pending();
        self.end_partial_line();
        // Single package commands keep their normal sudo wrapper. It can
        // prompt on /dev/tty, so wait for program output before drawing.
        self.awaiting_stdout =
            self.single_package && plan.privilege.requires_sudo(privilege_context);
        let action = if self.single_package {
            let verb = if plan.operation == crate::domain::OperationKind::Remove {
                "Removing"
            } else {
                "Installing"
            };
            format!(
                "{verb} {}",
                plan.package_id.as_deref().unwrap_or(&plan.action)
            )
        } else {
            plan.action.clone()
        };
        self.active = Some(ActiveOperation {
            backend_name: plan.backend_name.clone(),
            action,
            elapsed: Duration::ZERO,
            percent: None,
            task: None,
            task_updates,
        });
        self.draw_footer();
    }

    pub fn finish_operation(
        &mut self,
        index: usize,
        total: usize,
        _backend_name: &str,
        _status: &OperationStatus,
        _message: Option<&str>,
        _elapsed: Duration,
    ) {
        self.total = total.max(1);
        self.flush_pending();
        self.end_partial_line();
        self.completed = self.completed.max(index).min(self.total);
        self.active = None;
        self.draw_footer();
    }

    pub fn record_outcome(
        &mut self,
        index: usize,
        total: usize,
        _backend_name: &str,
        _status: &OperationStatus,
        _message: Option<&str>,
    ) {
        self.total = total.max(1);
        self.flush_pending();
        self.end_partial_line();
        self.completed = self.completed.max(index).min(self.total);
        self.active = None;
        self.draw_footer();
    }

    pub fn set_total(&mut self, total: usize) {
        self.total = total.max(1);
        self.draw_footer();
    }

    /// Removes the progress line and moves prompts onto an ordinary fresh line.
    pub fn prepare_for_prompt(&mut self) {
        self.flush_pending();
        self.end_partial_line();
        self.clear_footer();
        self.write_raw("\n");
    }

    /// Redraws progress only after the terminal prompt has fully completed.
    pub fn resume_after_prompt(&mut self) {
        self.native_partial_visible = false;
        self.draw_footer();
    }

    pub fn queue_extended(&mut self, total: usize, _backend_name: &str, _added: usize) {
        self.set_total(total);
    }

    /// Permanently removes the live line. The caller can then print the normal
    /// summary without the progress renderer changing its contents.
    pub fn finish(&mut self) {
        self.flush_pending();
        self.end_partial_line();
        self.completed = self.total;
        self.active = None;
        self.draw_footer();
        self.clear_footer();
    }

    pub(crate) fn finish_package(&mut self, success: bool, elapsed: Duration) {
        self.flush_pending();
        self.end_partial_line();
        if success {
            self.awaiting_stdout = false;
            if let Some(active) = &mut self.active {
                active.percent = Some(100);
                active.action = active
                    .action
                    .replacen("Installing ", "Installed ", 1)
                    .replacen("Removing ", "Removed ", 1);
                active.elapsed = elapsed;
            }
            self.draw_footer();
            if self.footer_rows == 2 {
                self.write_raw("\x1b[1B");
            }
            self.write_raw("\n");
            self.footer_rows = 0;
        } else {
            self.clear_footer();
        }
        self.active = None;
    }

    fn end_partial_line(&mut self) {
        if self.native_partial_visible {
            self.write_raw("\n");
            self.native_partial_visible = false;
        }
    }

    fn draw_footer(&mut self) {
        if self.io_failed || self.native_partial_visible || self.awaiting_stdout {
            return;
        }

        let (columns, height) = terminal_size();
        let width = columns.saturating_sub(1);
        let rows = if height > 0 && height < 4 { 1 } else { 2 };
        let (label, bar) = self.footer_text(width);

        // Start at the bottom even when the command began in a mostly empty
        // window. After that, redraw in place. Line feeds scroll native logs
        // naturally, including in terminals that ignore saved scroll regions.
        let dock = self.footer_rows == 0 || self.screen_height != height;
        let mut frame = String::from(self.erase_sequence());
        if dock {
            frame.push_str("\x1b[999B\r");
        }
        if rows == 2 {
            frame.push_str(&label);
            frame.push_str("\r\n");
        }
        frame.push_str(&bar);
        frame.push('\r');
        if rows == 2 {
            frame.push_str("\x1b[1A");
        }
        self.write_raw(&frame);
        self.screen_height = height;
        if !self.io_failed {
            self.footer_rows = rows;
        }
    }

    fn footer_text(&self, width: usize) -> (String, String) {
        let percentage = self.overall_percentage();
        let waiting = self
            .active
            .as_ref()
            .filter(|active| active.percent.is_none());
        let unknown = self.single_package && waiting.is_some();
        let amount = if unknown {
            " -- ".to_owned()
        } else {
            format!("{percentage:>3}%")
        };
        let prefix = if width >= 42 {
            format!("Progress: [{amount}]")
        } else {
            amount.trim().to_owned()
        };
        let (detail, counter) = match &self.active {
            Some(active) => {
                let description = active.task.as_deref().unwrap_or(&active.action);
                let title = format!("{} · {description}", active.backend_name);
                let time = format_duration(active.elapsed);
                let count = if self.single_package {
                    time
                } else {
                    format!(
                        "{}/{} · {time}",
                        (self.completed + 1).min(self.total),
                        self.total
                    )
                };
                (
                    sanitize_terminal_text(title.as_bytes()).replace(['\n', '\t'], " "),
                    count,
                )
            }
            None => (
                format!("{}/{} complete", self.completed, self.total),
                String::new(),
            ),
        };
        let counter = if width >= prefix.len() + display_width(&counter) + 10 {
            counter
        } else {
            String::new()
        };
        let detail_width = width.saturating_sub(prefix.len() + display_width(&counter) + 2);
        let detail = truncate(&detail, detail_width.saturating_sub(1));
        let gap = " ".repeat(detail_width.saturating_sub(display_width(&detail)));
        let label = if width <= prefix.len() + 2 {
            truncate(&prefix, width)
        } else if self.color {
            format!("\x1b[1;38;5;117m{prefix}\x1b[0m  {detail}{gap}\x1b[38;5;215m{counter}\x1b[0m")
        } else {
            format!("{prefix}  {detail}{gap}{counter}")
        };

        let filled = usize::from(percentage) * width / 100;
        let remaining = width - filled;
        // Unknown native progress is activity, not an estimated percentage.
        // The moving segment never changes the completed portion of the queue.
        let (offset, pulse) = if let Some(active) = waiting {
            let pulse = (width / 12).clamp(2, 10).min(remaining);
            let span = remaining - pulse;
            let phase = (active.elapsed.as_millis() % 3600) as usize;
            let offset = (1800 - phase.abs_diff(1800)) * span / 1800;
            (offset, pulse)
        } else {
            (0, 0)
        };
        let tail = remaining - offset - pulse;
        let bar = if self.color {
            format!(
                "\x1b[38;5;79m{}\x1b[38;5;240m{}\x1b[38;5;117m{}\x1b[38;5;240m{}\x1b[0m",
                "█".repeat(filled),
                "░".repeat(offset),
                "▓".repeat(pulse),
                "░".repeat(tail)
            )
        } else {
            format!(
                "{}{}{}{}",
                "#".repeat(filled),
                ".".repeat(offset),
                "=".repeat(pulse),
                ".".repeat(tail)
            )
        };
        (label, bar)
    }

    fn overall_percentage(&self) -> u8 {
        let total = self.total.max(1);
        let completed = self.completed.min(total);
        let active = self
            .active
            .as_ref()
            .and_then(|active| active.percent)
            .map(usize::from)
            .unwrap_or(0);
        (((completed * 100 + active) / total).min(100)) as u8
    }

    fn erase_sequence(&self) -> &'static str {
        match self.footer_rows {
            0 => "",
            // From the start of our footer to the end of the screen. This
            // includes any continuation rows created by terminal reflow.
            _ => "\r\x1b[J\x1b[2K",
        }
    }

    fn clear_footer(&mut self) {
        if self.footer_rows > 0 {
            self.write_raw(self.erase_sequence());
            self.footer_rows = 0;
        }
    }

    fn write_log_line(&mut self, line: &str) {
        self.clear_footer();
        self.write_raw(line);
        self.write_raw("\n");
    }

    fn flush_pending(&mut self) {
        let stdout = std::mem::take(&mut self.stdout_pending);
        let stderr = std::mem::take(&mut self.stderr_pending);
        if !stdout.is_empty() {
            self.write_log_line(&stdout);
        }
        if !stderr.is_empty() {
            self.write_log_line(&stderr);
        }
    }

    fn accept_output(&mut self, stream: ProcessOutputStream, bytes: &[u8]) {
        if self.io_failed {
            return;
        }

        let mut pending = match stream {
            ProcessOutputStream::Stdout => std::mem::take(&mut self.stdout_pending),
            ProcessOutputStream::Stderr => std::mem::take(&mut self.stderr_pending),
        };
        pending.push_str(&sanitize_terminal_text(bytes));
        if let Some(percent) = extract_percentage(pending.as_bytes()) {
            if let Some(active) = &mut self.active {
                active.percent = Some(
                    active
                        .percent
                        .map_or(percent, |current| current.max(percent)),
                );
            }
        }
        let mut complete_lines = Vec::new();
        while let Some(newline) = pending.find('\n') {
            complete_lines.push(pending[..newline].to_owned());
            pending.drain(..=newline);
        }
        if pending.len() >= MAX_PENDING_OUTPUT {
            complete_lines.push(std::mem::take(&mut pending));
        }
        match stream {
            ProcessOutputStream::Stdout => self.stdout_pending = pending,
            ProcessOutputStream::Stderr => self.stderr_pending = pending,
        }
        for line in complete_lines {
            self.write_log_line(&line);
        }
        self.draw_footer();
    }

    /// Streams a sanitized interactive child immediately, including prompts
    /// that do not end in a newline. The progress footer stays hidden while a
    /// partial line is visible so it cannot overwrite the native prompt.
    fn accept_interactive_output(&mut self, bytes: &[u8]) {
        if self.io_failed {
            return;
        }

        let projected = sanitize_terminal_text(bytes);
        if let Some(percent) = extract_percentage(projected.as_bytes()) {
            if let Some(active) = &mut self.active {
                active.percent = Some(
                    active
                        .percent
                        .map_or(percent, |current| current.max(percent)),
                );
            }
        }
        if projected.is_empty() {
            return;
        }

        self.clear_footer();
        self.write_raw(&projected);
        self.native_partial_visible = !projected.ends_with('\n');
        self.draw_footer();
    }

    fn update_elapsed(&mut self, elapsed: Duration) {
        if let Some(active) = &mut self.active {
            active.elapsed = elapsed;
            if let Some(updates) = &active.task_updates {
                match updates.try_recv() {
                    Ok(task) => {
                        active.task = task.map(|task| {
                            sanitize_terminal_text(task.as_bytes()).replace(['\n', '\t'], " ")
                        });
                    }
                    Err(TryRecvError::Disconnected) => {
                        active.task = None;
                        active.task_updates = None;
                    }
                    Err(TryRecvError::Empty) => {}
                }
            }
        }
        self.draw_footer();
    }

    fn write_raw(&mut self, value: &str) {
        if self.io_failed {
            return;
        }
        let result = (|| -> io::Result<()> {
            let mut stdout = io::stdout().lock();
            stdout.write_all(value.as_bytes())?;
            stdout.flush()
        })();
        if result.is_err() {
            self.io_failed = true;
            self.footer_rows = 0;
        }
    }
}

impl Drop for MaintenanceTui {
    fn drop(&mut self) {
        self.clear_footer();
    }
}

impl ExecutionObserver for MaintenanceTui {
    fn observe(&mut self, plan: &ExecutionPlan, event: ProcessEvent) {
        match event {
            ProcessEvent::Output { stream, bytes } => {
                if matches!(stream, ProcessOutputStream::Stdout) && !bytes.is_empty() {
                    self.awaiting_stdout = false;
                }
                if plan.interactive || self.single_package {
                    self.accept_interactive_output(&bytes);
                } else {
                    self.accept_output(stream, &bytes);
                }
            }
            ProcessEvent::Tick { elapsed } | ProcessEvent::Heartbeat { elapsed } => {
                self.update_elapsed(elapsed)
            }
        }
    }

    fn handles_output(&self) -> bool {
        !self.io_failed
    }
}

pub(crate) fn terminal_width() -> usize {
    terminal_size().0.clamp(MIN_WIDTH, MAX_WIDTH)
}

fn terminal_size() -> (usize, usize) {
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        let mut size = unsafe { std::mem::zeroed::<libc::winsize>() };
        let result = unsafe { libc::ioctl(io::stdout().as_raw_fd(), libc::TIOCGWINSZ, &mut size) };
        if result == 0 && size.ws_col > 0 {
            return (usize::from(size.ws_col), usize::from(size.ws_row));
        }
    }
    let columns = env::var("COLUMNS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_WIDTH)
        .clamp(1, MAX_WIDTH);
    (columns, 0)
}

fn extract_percentage(bytes: &[u8]) -> Option<u8> {
    let mut latest = None;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'%' {
            continue;
        }
        let mut start = index;
        while start > 0 && bytes[start - 1].is_ascii_digit() && index - start < 3 {
            start -= 1;
        }
        if start == index || (start > 0 && bytes[start - 1].is_ascii_digit()) {
            continue;
        }
        if let Ok(value) = std::str::from_utf8(&bytes[start..index])
            .unwrap_or("")
            .parse::<u8>()
        {
            if value <= 100 {
                latest = Some(value);
            }
        }
    }
    latest
}

fn sanitize_terminal_text(bytes: &[u8]) -> String {
    let mut output = String::new();
    let decoded = String::from_utf8_lossy(bytes);
    let mut chars = decoded.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\u{1b}' {
            match chars.next() {
                Some('[') => {
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    let mut previous_escape = false;
                    for next in chars.by_ref() {
                        if next == '\u{7}' || (previous_escape && next == '\\') {
                            break;
                        }
                        previous_escape = next == '\u{1b}';
                    }
                }
                Some(_) | None => {}
            }
            continue;
        }
        match character {
            '\n' => output.push('\n'),
            '\t' => output.push('\t'),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' => output.push('\n'),
            value if value.is_control() => {}
            value => output.push(value),
        }
    }
    output
}

pub(crate) fn truncate(value: &str, max_width: usize) -> String {
    if display_width(value) <= max_width {
        return value.to_owned();
    }
    if max_width == 0 {
        return String::new();
    }
    if max_width == 1 {
        return "…".to_owned();
    }
    let mut used = 0;
    let mut output = value
        .chars()
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used < max_width
        })
        .collect::<String>();
    output.push('…');
    output
}

fn display_width(value: &str) -> usize {
    value.chars().filter_map(UnicodeWidthChar::width).sum()
}

fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    if seconds < 60 {
        return format!("{seconds}s");
    }
    format!("{}m {}s", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::{extract_percentage, sanitize_terminal_text, truncate};

    #[test]
    fn upgrade_footer_uses_the_terminal_width_even_with_live_tasks() {
        // Build without writing an initial frame to the test runner.
        let mut tui = super::MaintenanceTui::new("install", 2, true);
        tui.single_package = false;
        tui.completed = 1;
        tui.active = Some(super::ActiveOperation {
            backend_name: "Snap".into(),
            action: "Refresh".into(),
            elapsed: std::time::Duration::from_secs(12),
            percent: Some(38),
            task: Some("Downloading firefox 38%".into()),
            task_updates: None,
        });
        for width in [0, 1, 15, 32, 79, 99, 159, 319] {
            let (label, bar) = tui.footer_text(width);
            let label = sanitize_terminal_text(label.as_bytes());
            let bar = sanitize_terminal_text(bar.as_bytes());
            assert!(super::display_width(&label) <= width);
            assert_eq!(super::display_width(&bar), width);
            assert_eq!(bar.matches('█').count(), 69 * width / 100);
            if width >= 79 {
                assert!(label.contains("Progress: [ 69%]"));
                assert!(label.contains("Downloading firefox 38%"));
                assert!(label.ends_with("2/2 · 12s"));
            }
        }
    }

    #[test]
    fn activity_moves_without_advancing_the_queue() {
        let mut tui = super::MaintenanceTui::new("install", 4, false);
        tui.single_package = false;
        tui.completed = 1;
        tui.active = Some(super::ActiveOperation {
            backend_name: "APT".into(),
            action: "Upgrade packages".into(),
            elapsed: std::time::Duration::ZERO,
            percent: None,
            task: None,
            task_updates: None,
        });
        let (label, first) = tui.footer_text(100);
        tui.active.as_mut().unwrap().elapsed = std::time::Duration::from_millis(850);
        let (_, later) = tui.footer_text(100);
        assert!(label.contains("25%"));
        assert_ne!(first, later);
        for line in [first, later] {
            assert_eq!(line.len(), 100);
            assert_eq!(line.matches('#').count(), 25);
        }
        assert_eq!(truncate("更新 apt", 4), "更…");
    }

    #[test]
    fn terminal_projection_removes_control_sequences_but_keeps_text() {
        let output = sanitize_terminal_text(b"ok\x1b[31m red\x1b[0m\r\n\x1b]0;title\x07done\x08");

        assert_eq!(output, "ok red\ndone");
    }

    #[test]
    fn terminal_projection_turns_carriage_returns_into_safe_lines() {
        let output = sanitize_terminal_text(b"first\rsecond\r\nthird");

        assert_eq!(output, "first\nsecond\nthird");
    }

    #[test]
    fn apt_style_percentages_are_detected_from_streamed_output() {
        assert_eq!(extract_percentage(b"Progress: [ 42%]"), Some(42));
        assert_eq!(extract_percentage(b"download 8% then 100%"), Some(100));
        assert_eq!(extract_percentage(b"version 1200%"), None);
        assert_eq!(extract_percentage(b"no percentage"), None);
    }

    #[test]
    fn truncation_never_exceeds_terminal_width() {
        assert_eq!(truncate("a deliberately long footer", 8), "a delib…");
        assert_eq!(truncate("value", 0), "");
    }
}

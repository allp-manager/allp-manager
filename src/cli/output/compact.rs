//! Short, scrollback-friendly views for interactive maintenance.
//! The classic and verbose renderers retain their complete diagnostics.
use super::{render_execution_plan_with_context, title_case, wrap_text, Renderer};
use crate::{
    cli::tui::{terminal_width, truncate},
    domain::{
        BackendOperationRecord, ExecutionPlan, MultiOperationReport, OperationStatus as Status,
        RuntimePrivilegeContext,
    },
};
use std::time::Duration;

impl Renderer {
    pub(crate) fn compact(&self) -> bool {
        self.inline && self.verbose == 0
    }

    pub(crate) fn operation_banner(&self, operation: &str, dry_run: bool) {
        let name = title_case(operation);
        let mode = if dry_run { "DRY RUN" } else { "REVIEW" };
        self.banner(&name, mode);
    }

    fn banner(&self, name: &str, mode: &str) {
        let rule = self.rule(11 + name.chars().count() + mode.chars().count());
        println!(
            "{}  {} {} {}",
            self.style(" ALLP ", "1;38;2;25;22;18;48;2;246;177;75"),
            self.bold(name),
            rule,
            self.info_style(mode)
        );
    }

    pub(crate) fn report_title(&self, title: &str, summary: &str) {
        if self.compact() {
            self.banner(title, summary);
        } else {
            println!("{}", self.heading(title));
        }
    }

    pub(super) fn report_section(&self, title: &str) {
        if self.compact() {
            self.section(title);
        } else {
            println!("\n{title}");
        }
    }

    fn rule(&self, used: usize) -> String {
        let width = terminal_width().min(100).saturating_sub(used);
        self.style(&"─".repeat(width), "38;5;239")
    }

    fn section(&self, title: &str) {
        println!(
            "\n{} {}",
            self.heading(title),
            self.rule(title.chars().count() + 4)
        );
    }

    pub(crate) fn scan_message(&self, done: usize, total: usize, name: &str) -> String {
        let width = terminal_width();
        let size = width.saturating_sub(39).max(5);
        let filled = done * size / total.max(1);
        let count = format!("{done}/{total}");
        let available = width.saturating_sub(size + count.len() + 9);
        format!(
            "{}{}  {}  {}",
            self.success(&"█".repeat(filled)),
            self.style(&"░".repeat(size - filled), "38;5;240"),
            self.bold(&count),
            truncate(name, available)
        )
    }

    pub(crate) fn scan_finished(&self, total: usize, elapsed: Duration) {
        if self.compact() && total > 0 {
            let label = format!("Sources checked  ·  {:.1}s", elapsed.as_secs_f32());
            println!(
                "{} {}",
                self.success("✔"),
                self.scan_message(total, total, &label)
            );
        }
    }

    pub(crate) fn maintenance_plan(
        &self,
        plans: &[ExecutionPlan],
        context: &RuntimePrivilegeContext,
    ) {
        if !self.compact() {
            return self.planned_operations(plans, context);
        }
        if plans.is_empty() {
            println!("  {}", self.muted("No commands scheduled."));
            return;
        }
        let admin = plans
            .iter()
            .filter(|p| p.privilege.requires_sudo(context))
            .count();
        let mut title = format!(
            "Plan  ·  {} {}",
            plans.len(),
            if plans.len() == 1 {
                "action"
            } else {
                "actions"
            }
        );
        if admin > 0 {
            title.push_str(&format!("  ·  {admin} with sudo"));
        }
        self.section(&title);
        let width = plans
            .iter()
            .map(|p| p.backend_name.chars().count())
            .max()
            .unwrap_or(0)
            .min(20);
        let line_width = terminal_width().min(100).saturating_sub(1);
        for (index, plan) in plans.iter().enumerate() {
            let sudo = plan.privilege.requires_sudo(context);
            let access = if sudo {
                "sudo"
            } else {
                plan.privilege.label(context)
            };
            let badge = if sudo {
                self.warning(access)
            } else {
                self.muted(access)
            };
            let manager = format!("{:<width$}", plan.backend_name);
            let action = match &plan.package_id {
                Some(id) if !plan.action.contains(id) => format!("{} · {id}", plan.action),
                _ => plan.action.clone(),
            };
            let used = 6 + manager.chars().count() + action.chars().count() + access.len();
            let gap = if used + 2 <= line_width {
                " ".repeat(line_width - used)
            } else {
                "\n    ".to_owned()
            };
            println!(
                "{}  {}  {action}{gap}{badge}",
                self.info_style(&format!("{:02}", index + 1)),
                self.bold(&manager)
            );
            for (key, value) in &plan.details {
                println!("    {}  {value}", self.muted(key));
            }
            // Keep the exact native command copyable, including env and privilege flags.
            println!(
                "    {} {}",
                self.warning("$"),
                self.muted(&render_execution_plan_with_context(plan, context))
            );
        }
    }

    pub(super) fn compact_summary(
        &self,
        report: &MultiOperationReport,
        visible: &[&BackendOperationRecord],
        dry_run: bool,
        explicitly_selected: bool,
    ) {
        self.section(&format!("{} Summary", title_case(&report.operation)));
        let mut collapsed = visible.len() < report.records.len();
        for status in [Status::UpToDate, Status::NotApplicable] {
            if explicitly_selected {
                break;
            }
            let names = visible
                .iter()
                .filter(|r| r.status == status && r.command.is_none())
                .map(|r| r.backend_name.as_str())
                .collect::<Vec<_>>();
            if names.is_empty() {
                continue;
            }
            collapsed = true;
            let label = format!("{:<15}", status.label());
            let detail = wrap_text(
                &names.join(", "),
                terminal_width().saturating_sub(21).max(10),
            )
            .replace('\n', "\n                   ");
            println!(
                "{} {}  {detail}",
                self.status_marker(&status),
                self.bold(&label)
            );
        }
        let mut planned = 0;
        for record in visible {
            if dry_run && record.status == Status::DryRun {
                planned += 1;
                continue;
            }
            if !explicitly_selected
                && record.command.is_none()
                && matches!(record.status, Status::NotApplicable | Status::UpToDate)
            {
                continue;
            }
            if matches!(record.status, Status::Protected | Status::Unavailable) {
                let message = record.message.as_deref().unwrap_or_default();
                let short = if message.starts_with("no active Python environment or project .venv")
                {
                    "activate a virtual environment"
                } else if message.starts_with(
                    "upgrading installed Cargo binaries requires the optional cargo-update",
                ) {
                    "requires cargo-update (cargo install cargo-update)"
                } else {
                    message
                };
                let detail = if short.is_empty() {
                    record.backend_name.clone()
                } else {
                    format!("{} · {short}", record.backend_name)
                };
                let text = wrap_text(&detail, terminal_width().saturating_sub(20).max(12))
                    .replace('\n', "\n                   ");
                collapsed |= message != short;
                println!(
                    "{} {}  {text}",
                    self.status_marker(&record.status),
                    self.warning(&format!("{:<15}", record.status.label()))
                );
                continue;
            }
            self.maintenance_record(record, 15, false);
        }
        if collapsed {
            println!("  {}", self.muted("Use --verbose for full diagnostics."));
        }
        let failed = report.has_failures();
        let cancelled = visible.iter().any(|r| r.status == Status::Cancelled);
        let deferred = visible.iter().any(|r| r.status == Status::Deferred);
        let empty = !visible.iter().any(|r| r.command.is_some());
        let mut result = if dry_run {
            if failed {
                "Preview incomplete"
            } else {
                "Dry run completed"
            }
        } else if failed {
            "Needs attention"
        } else if cancelled {
            "Cancelled"
        } else if deferred {
            "Finished with deferred targets"
        } else if empty {
            "Nothing scheduled"
        } else {
            "Finished"
        }
        .to_owned();
        if dry_run {
            result.push_str(&format!("  ·  {planned} planned  ·  0 commands executed"));
        }
        let icon = if failed {
            self.error("✖")
        } else if !dry_run && (cancelled || deferred || empty) {
            self.info_style("ℹ")
        } else {
            self.success("✔")
        };
        println!("\n{icon} {}", self.bold(&result));
    }
}

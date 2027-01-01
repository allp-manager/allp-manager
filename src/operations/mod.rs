pub mod detect;
pub mod info;
pub mod install;
pub mod list;
mod maintenance;
pub mod profile;
pub mod remove;
pub mod search;
pub mod update;
pub mod upgrade;

use crate::{
    cli::Renderer,
    discovery::{DetectedBackend, DetectedBackendSet, DiscoveryReport},
    domain::{
        AllpError, AllpResult, BackendIssue, DeveloperTarget, ExecutionPlan, OperationKind,
        RuntimePrivilegeContext, SearchScope,
    },
    execution::{ProcessRunner, ProcessStatus},
};
use std::path::Path;

#[derive(Clone, Copy)]
pub struct OperationContext<'a> {
    pub backends: &'a DetectedBackendSet,
    pub discovery: &'a DiscoveryReport,
    pub runner: &'a dyn ProcessRunner,
    pub renderer: &'a Renderer,
    pub privilege_context: &'a RuntimePrivilegeContext,
    pub dry_run: bool,
    pub no_interactive: bool,
    pub no_tui: bool,
    pub yes: bool,
    pub allow_bootstrap: bool,
    pub allow_stale_metadata: bool,
    pub verbose: u8,
    pub state_dir: &'a Path,
    pub config_dir: &'a Path,
    pub backend_filter: Option<&'a str>,
    pub selected_sources: Option<&'a [String]>,
    pub search_scope: Option<SearchScope>,
    pub target: Option<DeveloperTarget>,
    pub root_context_notice_shown: bool,
}

impl<'a> OperationContext<'a> {
    pub fn with_backend_filter<'b>(
        &'b self,
        backend_filter: Option<&'b str>,
    ) -> OperationContext<'b> {
        OperationContext {
            backend_filter,
            ..*self
        }
    }

    pub fn effective_search_scope(&self) -> SearchScope {
        self.search_scope.unwrap_or_else(|| {
            if self.backend_filter.is_some() {
                SearchScope::AllSources
            } else {
                SearchScope::AppsAndTools
            }
        })
    }

    /// Execute a reviewed install/removal with the same command and stdin as
    /// classic mode. Never intercept bootstrap scripts or native review UIs.
    pub(crate) fn execute_package(&self, plan: &ExecutionPlan) -> AllpResult<ProcessStatus> {
        let native_review = !matches!(
            plan.operation,
            OperationKind::Install | OperationKind::Remove
        ) || self
            .backends
            .get(&plan.backend_id)
            .is_some_and(|runtime| runtime.backend.maintenance_requires_terminal());
        execute_package(
            self.renderer,
            self.runner,
            plan,
            self.privilege_context,
            self.no_interactive,
            self.no_tui || native_review,
        )
    }

    pub(crate) fn menu_color(&self) -> Option<bool> {
        self.renderer.menu_color()
    }

    pub fn source_selected(&self, id: &str) -> bool {
        self.selected_sources
            .is_none_or(|ids| ids.iter().any(|selected| selected == id))
    }

    pub fn eligible_backends(&self) -> AllpResult<Vec<&DetectedBackend>> {
        if let Some(filter) = self.backend_filter {
            let backend = self
                .backends
                .get(filter)
                .ok_or_else(|| AllpError::BackendNotDetected(filter.to_owned()))?;
            if let Some(scope) = self.search_scope {
                if scope != SearchScope::AllSources
                    && !scope.matches_backend_domains(backend.backend.package_domains())
                {
                    return Err(AllpError::InvalidInput(format!(
                        "--from {filter} is outside --scope {}; use --scope all or remove one selector",
                        scope.cli_value()
                    )));
                }
            }
            return Ok(vec![backend]);
        }

        let mut backends = self
            .backends
            .iter()
            .filter(|b| self.source_selected(b.backend.id()))
            .collect::<Vec<_>>();
        if let Some(scope) = self.search_scope {
            if scope != SearchScope::AllSources {
                backends.retain(|backend| {
                    scope.matches_backend_domains(backend.backend.package_domains())
                });
            }
        }
        Ok(backends)
    }

    pub fn backend(&self, backend_id: &str) -> AllpResult<&DetectedBackend> {
        self.backends
            .get(backend_id)
            .ok_or_else(|| AllpError::BackendNotDetected(backend_id.to_owned()))
    }
}

pub(crate) fn execute_package(
    renderer: &Renderer,
    runner: &dyn ProcessRunner,
    plan: &ExecutionPlan,
    privilege_context: &RuntimePrivilegeContext,
    no_interactive: bool,
    no_tui: bool,
) -> AllpResult<ProcessStatus> {
    let Some(mut progress) =
        renderer.maintenance_tui(plan.operation.as_str(), 1, no_interactive, no_tui)
    else {
        renderer.execution_started(1, 1, plan, privilege_context);
        return runner.execute(plan);
    };
    progress.start_operation(1, 1, plan, privilege_context, None);
    let start = std::time::Instant::now();
    let result = runner.execute_with_observer(plan, &mut progress);
    progress.finish_package(
        result.as_ref().is_ok_and(|status| status.success),
        start.elapsed(),
    );
    result
}

pub(crate) fn incomplete_backend_error(operation: &str, issues: &[BackendIssue]) -> AllpError {
    let details = issues
        .iter()
        .map(|issue| format!("{}: {}", issue.backend_name, issue.message))
        .collect::<Vec<_>>()
        .join("\n");
    AllpError::PartialFailure(format!(
        "{operation} could not use an incomplete backend result.\n{details}\nUse --from to choose a working backend explicitly."
    ))
}

pub fn validate_package_id(package_id: &str) -> AllpResult<()> {
    if package_id.is_empty() {
        return Err(AllpError::InvalidInput(
            "package identifier cannot be empty".to_owned(),
        ));
    }
    if package_id.starts_with('-') {
        return Err(AllpError::InvalidInput(format!(
            "package identifier '{package_id}' begins with '-' and is unsafe to pass to a native manager"
        )));
    }
    if package_id.contains('\0') {
        return Err(AllpError::InvalidInput(
            "package identifier contains a NUL byte".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_package_id;

    #[test]
    fn rejects_package_ids_that_could_be_native_options() {
        let error = validate_package_id("-danger").expect_err("leading dash must be rejected");

        assert_eq!(error.exit_code(), 2);
    }

    #[test]
    fn accepts_normal_package_ids() {
        validate_package_id("git-scm").expect("ordinary package ID should be accepted");
    }
}

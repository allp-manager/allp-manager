//! Resolve Go modules by import path. A module lookup does not guarantee
//! that the requested subdirectory contains an executable main package.
use crate::{
    backends::{
        contract::command_path, util::capture_checked_with_privilege, Backend, CommandMap,
        CommandRequirement,
    },
    domain::{
        AllpError, AllpResult, BackendCategory, BackendSearchReport, Capability, ExecutionPlan,
        MatchKind, NativeCommand, OperationKind, PackageCandidate, PackageDomain, PackageInfo,
        PrivilegeRequirement,
    },
    execution::ProcessRunner,
};
use serde::Deserialize;

pub struct GoBackend;

const USER: PrivilegeRequirement = PrivilegeRequirement::OriginalUserRequired;
const SCOPE: &str = "user tools (GOBIN or GOPATH/bin)";
const KIND: &str = "Go command";
const NOTE: &str =
    "Module resolved. Go checks that the requested package is an executable at install time.";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Module {
    path: String,
    version: String,
}

fn valid_version(version: &str) -> bool {
    version == "latest"
        || (version.starts_with('v')
            && version.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
            && version
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".+-".contains(&c)))
}

fn import_path(query: &str) -> Option<(&str, &str)> {
    let (path, version) = query.split_once('@').unwrap_or((query, "latest"));
    let (host, _) = path.split_once('/')?;
    if !host.contains('.')
        || !valid_version(version)
        || path.contains("..")
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
        || !path.split('/').all(|s| {
            !s.is_empty()
                && !s.starts_with(['.', '-'])
                && !s.ends_with('.')
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-_~".contains(&c))
        })
    {
        return None;
    }
    Some((path, version))
}

impl GoBackend {
    fn resolve(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        query: &str,
    ) -> AllpResult<(Module, String)> {
        let (path, version) = import_path(query).ok_or_else(|| {
            AllpError::InvalidInput(
                "Go needs an import path such as golang.org/x/tools/gopls@latest".into(),
            )
        })?;
        let go = command_path(self, commands, "go")?;
        // cmd/name is normally a package within a larger module. Never
        // substitute the parent module for the user's installation target.
        let mut module = path;
        loop {
            let command = NativeCommand::new(go)
                .args(["list", "-m", "-json", "-mod=readonly"])
                .arg(format!("{module}@{version}"))
                .env("GOWORK", "off");
            let output = match capture_checked_with_privilege(self, runner, command, USER) {
                Ok(output) => output,
                Err(AllpError::CommandFailed { stderr, .. })
                    if stderr.contains("404 Not Found")
                        || stderr.contains("no matching versions")
                        || stderr.contains("unknown revision")
                        || stderr.contains("not found:")
                        || (stderr.contains("reading file://")
                            && stderr.contains("no such file or directory")) =>
                {
                    if let Some((parent, _)) = module.rsplit_once('/') {
                        if parent.contains('/') {
                            module = parent;
                            continue;
                        }
                    }
                    return Err(AllpError::PackageNotFound(query.into()));
                }
                Err(error) => return Err(error),
            };
            let parsed: Module = serde_json::from_str(&output).map_err(|e| AllpError::Parse {
                backend: self.id().into(),
                message: e.to_string(),
            })?;
            if parsed.path != module
                || !valid_version(&parsed.version)
                || parsed.version == "latest"
            {
                return Err(AllpError::Parse {
                    backend: self.id().into(),
                    message: "unexpected Go module identity or version".into(),
                });
            }
            return Ok((parsed, output));
        }
    }
}

impl Backend for GoBackend {
    fn id(&self) -> &'static str {
        "go"
    }
    fn display_name(&self) -> &'static str {
        "Go / Modules"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["golang"]
    }
    fn category(&self) -> BackendCategory {
        BackendCategory::Development
    }
    fn package_domains(&self) -> &'static [PackageDomain] {
        &[PackageDomain::Go]
    }
    fn capabilities(&self) -> &'static [Capability] {
        &[Capability::Search, Capability::Install, Capability::Info]
    }
    fn command_requirements(&self) -> &'static [CommandRequirement] {
        &[CommandRequirement {
            key: "go",
            alternatives: &["go"],
        }]
    }
    fn search(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        query: &str,
    ) -> AllpResult<BackendSearchReport> {
        // No global keyword index in the Go CLI: do not send unrelated searches to a proxy.
        if import_path(query).is_none() {
            return Ok(BackendSearchReport::default());
        }
        let module = match self.resolve(commands, runner, query) {
            Ok((m, _)) => m,
            Err(AllpError::PackageNotFound(_)) => return Ok(BackendSearchReport::default()),
            Err(e) => return Err(e),
        };
        Ok(BackendSearchReport::complete(vec![PackageCandidate {
            backend_id: self.id().into(),
            backend_name: self.display_name().into(),
            category: self.category(),
            domain: PackageDomain::Go,
            package_id: query.into(),
            display_name: query.into(),
            version: Some(module.version),
            description: Some(NOTE.into()),
            source: Some(module.path),
            installers: vec!["go".into()],
            artifact_kind: KIND.into(),
            scope: Some(SCOPE.into()),
            match_kind: MatchKind::Exact,
            identity: PackageCandidate::infer_identity(MatchKind::Exact, PackageDomain::Go, KIND),
            metadata: Default::default(),
        }]))
    }
    fn raw_info(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        id: &str,
    ) -> AllpResult<String> {
        self.resolve(commands, runner, id).map(|(_, output)| output)
    }
    fn info(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        id: &str,
    ) -> AllpResult<PackageInfo> {
        let (module, _) = self.resolve(commands, runner, id)?;
        Ok(PackageInfo {
            backend_id: self.id().into(),
            backend_name: self.display_name().into(),
            category: self.category(),
            domain: PackageDomain::Go,
            package_id: id.into(),
            display_name: id.into(),
            version: Some(module.version),
            description: Some(NOTE.into()),
            source: Some(module.path),
            scope: Some(SCOPE.into()),
            artifact_kind: Some(KIND.into()),
            installed: None,
            extra: vec![],
        })
    }
    fn plan_install(
        &self,
        commands: &CommandMap,
        candidate: &PackageCandidate,
    ) -> AllpResult<ExecutionPlan> {
        let (path, _) = import_path(&candidate.package_id)
            .ok_or_else(|| AllpError::InvalidInput("invalid Go import path".into()))?;
        let version = candidate
            .version
            .as_deref()
            .filter(|v| valid_version(v) && *v != "latest")
            .ok_or_else(|| AllpError::InvalidInput("missing resolved Go version".into()))?;
        Ok(ExecutionPlan {
            backend_id: self.id().into(),
            backend_name: self.display_name().into(),
            operation: OperationKind::Install,
            action: "Build and install Go command".into(),
            package_id: Some(candidate.package_id.clone()),
            source: candidate.source.clone(),
            scope: Some(SCOPE.into()),
            details: vec![("Build".into(), NOTE.into())],
            command: NativeCommand::new(command_path(self, commands, "go")?)
                .arg("install")
                .arg(format!("{path}@{version}")),
            privilege: USER,
            requires_root: false,
            interactive: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allows_only_remote_versioned_or_unversioned_paths() {
        assert_eq!(
            import_path("golang.org/x/tools/gopls"),
            Some(("golang.org/x/tools/gopls", "latest"))
        );
        assert!(import_path("example.org/mod/v2/cmd/name@v2.3.0-rc.1").is_some());
        for input in [
            "-x",
            "./cmd",
            "cmd/thing",
            "example.org/repo/...",
            "a.b/../bad",
            "example.org/a@v1@v2",
            "example.org/a@-x",
            "a.b/tool;echo",
        ] {
            assert!(import_path(input).is_none(), "{input}");
        }
    }
}

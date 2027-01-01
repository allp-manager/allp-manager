//! Optional presentation layer. Only Rust resolves indices, validates arguments
//! and invokes Allp. Native programs always get their original terminal back.
use crate::{
    bootstrap,
    discovery::{path::find_executable, DetectedBackendSet},
    domain::{AllpError, AllpResult, Capability, SearchScope},
    execution::privilege::is_effective_root,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::{Command, Stdio},
};

const SCRIPT: &str = include_str!("picker.js");
const SCOPES: [SearchScope; 3] = [
    SearchScope::AppsAndTools,
    SearchScope::DeveloperEcosystems,
    SearchScope::AllSources,
];

fn runtime() -> Option<PathBuf> {
    if !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || !io::stderr().is_terminal()
        || std::env::var("TERM").is_ok_and(|term| term == "dumb")
        || is_effective_root()
    {
        return None;
    }
    find_executable("node").filter(|path| path.is_absolute())
}

pub(crate) fn available() -> bool {
    runtime().is_some()
}

fn invalid_reply() -> AllpError {
    AllpError::InvalidInput("invalid terminal selection; no action taken".into())
}

/// Missing runtime or unsupported terminal => caller keeps its line-oriented UI.
/// After interaction starts, a lost or malformed reply must never imply consent.
fn show<T: DeserializeOwned>(mut view: Value, color: bool) -> AllpResult<Option<T>> {
    let Some(node) = runtime() else {
        return Ok(None);
    };
    view["color"] = json!(color);

    let child = Command::new(node)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .args(["--input-type=commonjs", "-e", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let Ok(mut child) = child else {
        return Ok(None);
    };
    let sent = child
        .stdin
        .take()
        .unwrap()
        .write_all(view.to_string().as_bytes());
    let output = child.wait_with_output()?;
    if output.status.code() == Some(78) {
        return Ok(None);
    }
    if !output.status.success() || sent.is_err() {
        return Err(invalid_reply());
    }
    serde_json::from_slice(&output.stdout)
        .map(Some)
        .map_err(|_| invalid_reply())
}

#[derive(Deserialize)]
struct SourceReply {
    scope: usize,
    indices: Vec<usize>,
}

pub(crate) fn select_sources(
    backends: &DetectedBackendSet,
    query: &str,
    install: bool,
    color: bool,
) -> AllpResult<Option<(SearchScope, Vec<String>)>> {
    let required = install.then_some(Capability::Install);
    let mut sources = Vec::new();
    for runtime in backends.iter() {
        let b = &runtime.backend;
        if b.has_capability(Capability::Search) && required.is_none_or(|cap| b.has_capability(cap))
        {
            let domains = b.package_domains();
            let detail = domains
                .iter()
                .map(|d| d.result_label())
                .collect::<Vec<_>>()
                .join(" · ");
            sources.push((
                b.id().to_owned(),
                b.display_name().to_owned(),
                detail,
                domains.to_vec(),
            ));
        }
    }
    for candidate in bootstrap::candidates_for_query(query, required, SearchScope::AllSources, None)
    {
        sources.push((
            candidate.backend_id,
            candidate.backend_name,
            candidate.artifact_kind,
            vec![candidate.domain],
        ));
    }
    if sources.is_empty() {
        return Ok(None);
    }
    let items: Vec<_> = sources
        .iter()
        .map(|(id, name, detail, domains)| {
            let scopes: Vec<_> = SCOPES
                .iter()
                .enumerate()
                .filter(|(_, s)| s.matches_backend_domains(domains))
                .map(|(i, _)| i)
                .collect();
            json!({"name":name, "tag":id, "detail":detail, "scopes":scopes})
        })
        .collect();
    let command = if install { "install" } else { "search" };
    let view = json!({"kind":"sources","title":"Search sources","command":format!("allp {command}"),
        "query":query, "scopes":SCOPES.map(|s| s.label()), "items":items});
    let Some(reply) = show::<Option<SourceReply>>(view, color)? else {
        return Ok(None);
    };
    let reply = reply.ok_or_else(cancelled)?;
    let scope = *SCOPES.get(reply.scope).ok_or_else(invalid_reply)?;
    let mut selected = Vec::new();
    for index in reply.indices {
        let (id, _, _, domains) = sources.get(index).ok_or_else(invalid_reply)?;
        if !scope.matches_backend_domains(domains) || selected.contains(id) {
            return Err(invalid_reply());
        }
        selected.push(id.clone());
    }
    if selected.is_empty() {
        return Err(invalid_reply());
    }
    Ok(Some((scope, selected)))
}

fn cancelled() -> AllpError {
    AllpError::InvalidInput("operation cancelled by user".into())
}

pub(crate) fn choose(title: &str, items: Vec<Value>, color: bool) -> AllpResult<Option<usize>> {
    let count = items.len();
    let Some(answer) =
        show::<Option<usize>>(json!({"kind":"choose","title":title,"items":items}), color)?
    else {
        return Ok(None);
    };
    let index = answer.ok_or_else(cancelled)?;
    if index >= count {
        return Err(invalid_reply());
    }
    Ok(Some(index))
}

/// A closed read-only view is a successful exit, unlike a cancelled mutation.
pub(crate) enum Browse {
    Classic,
    Closed,
    Chosen(usize),
}

pub(crate) fn browse(title: &str, items: Vec<Value>, color: bool) -> AllpResult<Browse> {
    let count = items.len();
    if count == 0 {
        return Ok(Browse::Classic);
    }
    let view = json!({"kind":"browse", "title":title, "items":items});
    match show::<Option<usize>>(view, color)? {
        None => Ok(Browse::Classic),
        Some(None) => Ok(Browse::Closed),
        Some(Some(i)) if i < count => Ok(Browse::Chosen(i)),
        _ => Err(invalid_reply()),
    }
}

pub(crate) fn select_packages(
    title: &str,
    items: Vec<Value>,
    color: bool,
) -> AllpResult<Option<Vec<usize>>> {
    checklist("packages", title, items, color)
}

pub(crate) fn select_actions(
    title: &str,
    items: Vec<Value>,
    color: bool,
) -> AllpResult<Option<Vec<usize>>> {
    checklist("plans", title, items, color)
}

fn checklist(
    kind: &str,
    title: &str,
    items: Vec<Value>,
    color: bool,
) -> AllpResult<Option<Vec<usize>>> {
    let count = items.len();
    let Some(answer) =
        show::<Option<SourceReply>>(json!({"kind":kind,"title":title,"items":items}), color)?
    else {
        return Ok(None);
    };
    let mut reply = answer.ok_or_else(cancelled)?;
    // A toggle must never reorder native operations or introduce duplicate packages.
    reply.indices.sort_unstable();
    if reply.indices.is_empty()
        || reply.indices.last().is_some_and(|i| *i >= count)
        || reply.indices.windows(2).any(|w| w[0] == w[1])
    {
        return Err(invalid_reply());
    }
    Ok(Some(reply.indices))
}

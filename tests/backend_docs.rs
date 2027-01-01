//! Keep both README tables in sync with the registered developer sources.
use allp::{backends::builtin_backends, domain::Capability};

#[test]
fn developer_rows_match_the_backend_catalog() {
    use Capability::*;
    let columns = [Search, Install, Remove, Update, Upgrade, List, Info];
    let backends = builtin_backends();
    for (file, markdown, no) in [
        ("README.md", include_str!("../README.md"), "no"),
        ("README.fa.md", include_str!("../README.fa.md"), "خیر"),
    ] {
        for backend in &backends {
            if !backend.package_domains().iter().any(|d| d.is_developer()) {
                continue;
            }
            let id = backend.id();
            let rows: Vec<_> = markdown
                .lines()
                .filter_map(|line| line.strip_prefix('|')?.strip_suffix('|'))
                .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
                .filter(|cells| {
                    cells.len() == columns.len() + 2
                        && cells[0]
                            .split([':', ' '])
                            .next()
                            .is_some_and(|s| s.eq_ignore_ascii_case(id))
                })
                .collect();
            assert_eq!(rows.len(), 1, "{file} needs one backend row for {id}");
            for (cell, capability) in rows[0][2..].iter().zip(columns) {
                assert!(!cell.is_empty(), "{file}: {id} {capability:?}");
                assert_eq!(
                    *cell != no,
                    backend.has_capability(capability),
                    "{file}: {id} {capability:?} is documented as '{cell}'"
                );
            }
        }
    }
}

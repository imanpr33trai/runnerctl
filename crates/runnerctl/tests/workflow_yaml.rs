//! Guards the GitHub Actions workflows against malformed YAML.
//!
//! The factory gate (`factory/checks.sh`) only runs cargo checks, so this is
//! the check that catches a broken `.github/workflows/*.yml` before it fails
//! in CI: every workflow file must parse as valid YAML.

use std::path::PathBuf;

fn workflow_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows")
}

fn workflow_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(workflow_dir())
        .expect("read .github/workflows directory")
        .map(|entry| entry.expect("read directory entry").path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("yml" | "yaml")
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn workflow_files_parse_as_yaml() {
    let files = workflow_files();
    assert!(
        !files.is_empty(),
        "expected at least one workflow in .github/workflows"
    );
    for path in files {
        let source = std::fs::read_to_string(&path).expect("read workflow file");
        yaml_rust2::YamlLoader::load_from_str(&source)
            .unwrap_or_else(|err| panic!("{} is not valid YAML: {err}", path.display()));
    }
}

// Structural assertions for ci.yml, plus one for the release.yml build
// matrix. The rest of `release.yml` (pins, permissions, publish steps) is out
// of scope here: it belongs to the release-publishing slice, so the checks
// below only touch its build matrix.

use yaml_rust2::Yaml;

fn load_yaml(path: &std::path::Path) -> Yaml {
    let source = std::fs::read_to_string(path).expect("read YAML file");
    let docs = yaml_rust2::YamlLoader::load_from_str(&source)
        .unwrap_or_else(|err| panic!("{} is not valid YAML: {err}", path.display()));
    assert!(!docs.is_empty(), "{} is empty", path.display());
    docs.into_iter().next().expect("first YAML document")
}

fn ci_yaml() -> Yaml {
    load_yaml(&workflow_dir().join("ci.yml"))
}

fn release_yaml() -> Yaml {
    load_yaml(&workflow_dir().join("release.yml"))
}

fn find<'a>(yaml: &'a Yaml, key: &str) -> Option<&'a Yaml> {
    yaml.as_hash()?.iter().find_map(|(k, v)| {
        (k.as_str() == Some(key) || *k == Yaml::Boolean(true) && key == "on").then_some(v)
    })
}

fn get<'a>(yaml: &'a Yaml, key: &str) -> &'a Yaml {
    find(yaml, key).unwrap_or_else(|| panic!("expected key `{key}` in YAML map"))
}

#[test]
fn ci_workflow_has_least_privilege_permissions() {
    let ci = ci_yaml();
    assert_eq!(
        get(&ci, "permissions").as_str(),
        None,
        "workflow permissions must be a mapping, not a scalar"
    );
    assert_eq!(
        get(get(&ci, "permissions"), "contents").as_str(),
        Some("read"),
        "ci.yml must grant only contents: read at workflow level"
    );
}

#[test]
fn ci_workflow_cancels_superseded_runs() {
    let ci = ci_yaml();
    let concurrency = get(&ci, "concurrency");
    assert_eq!(
        get(concurrency, "cancel-in-progress"),
        &Yaml::Boolean(true),
        "concurrency.cancel-in-progress must be true"
    );
}

#[test]
fn ci_workflow_pins_third_party_actions_to_full_shas() {
    let ci = ci_yaml();
    let mut pinned = 0;
    for (_, job) in get(&ci, "jobs")
        .as_hash()
        .expect("jobs must be a mapping")
        .iter()
    {
        for step in get(job, "steps").as_vec().expect("steps must be a list") {
            let Some(uses) = find(step, "uses").and_then(Yaml::as_str) else {
                continue; // run-only step, no action reference
            };
            if uses.starts_with("./") {
                continue; // not a third-party action reference
            }
            let (repo, version) = uses
                .split_once('@')
                .unwrap_or_else(|| panic!("`uses: {uses}` has no @ pin"));
            assert!(
                !repo.is_empty() && !version.is_empty(),
                "`uses: {uses}` is not a usable pin"
            );
            assert!(
                version.len() == 40 && version.bytes().all(|b| b.is_ascii_hexdigit()),
                "`uses: {uses}` must pin a full 40-hex commit SHA, got `{version}`"
            );
            pinned += 1;
        }
    }
    assert!(
        pinned >= 3,
        "expected several pinned actions in ci.yml, found {pinned}"
    );
}

#[test]
fn ci_workflow_has_schedule_and_dispatch_triggers() {
    let ci = ci_yaml();
    let triggers = get(&ci, "on");
    let schedule = get(triggers, "schedule")
        .as_vec()
        .unwrap_or_else(|| panic!("ci.yml must keep a `schedule` trigger"));
    assert!(
        schedule.iter().any(|entry| get(entry, "cron")
            .as_str()
            .is_some_and(|cron| cron.split_whitespace().count() == 5)),
        "schedule trigger must use a 5-field cron expression"
    );
    assert!(
        find(triggers, "workflow_dispatch").is_some(),
        "ci.yml must keep a workflow_dispatch trigger"
    );
}

#[test]
fn release_workflow_build_matrix_is_linux_and_windows_only() {
    let release = release_yaml();
    let jobs = get(&release, "jobs");
    let build = get(jobs, "build");
    let matrix = get(get(build, "strategy"), "matrix");
    let entries = get(matrix, "include")
        .as_vec()
        .expect("matrix.include must be a list");
    let mut targets: Vec<&str> = entries
        .iter()
        .map(|entry| {
            get(entry, "target")
                .as_str()
                .expect("matrix entry must have a string `target`")
        })
        .collect();
    targets.sort_unstable();
    assert_eq!(
        targets,
        vec![
            "aarch64-unknown-linux-gnu",
            "x86_64-pc-windows-msvc",
            "x86_64-unknown-linux-gnu",
        ],
        "release build matrix must contain exactly the Linux and Windows targets"
    );
    assert!(
        !targets.iter().any(|target| target.contains("apple-darwin")),
        "release build matrix must not contain an apple-darwin target"
    );
}

#[test]
fn dependabot_covers_cargo_and_github_actions() {
    let path = workflow_dir()
        .parent()
        .expect(".github directory")
        .join("dependabot.yml");
    let dependabot = load_yaml(&path);
    let ecosystems: Vec<&str> = get(&dependabot, "updates")
        .as_vec()
        .expect("dependabot updates must be a list")
        .iter()
        .map(|entry| {
            get(entry, "package-ecosystem")
                .as_str()
                .expect("package-ecosystem must be a string")
        })
        .collect();
    assert!(
        ecosystems.contains(&"cargo"),
        "dependabot must cover the cargo ecosystem, got {ecosystems:?}"
    );
    assert!(
        ecosystems.contains(&"github-actions"),
        "dependabot must cover the github-actions ecosystem, got {ecosystems:?}"
    );
}

//! Guards the GitHub Actions workflows against malformed YAML and against
//! regressions in the pipeline architecture.
//!
//! The factory gate (`factory/checks.sh`) only runs cargo checks, so this is
//! the check that catches a broken `.github/workflows/*.yml` before it fails
//! in CI. The structural assertions below pin the security posture that the
//! three-pipeline split (pr-ci.yml / push-ci.yml / release.yml, see
//! docs/CICD.md) relies on: read-only validation pipelines, SHA-pinned
//! actions, tag-triggered publishing only, and a Linux/Windows-only release
//! matrix.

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

use yaml_rust2::Yaml;

fn load_yaml(path: &std::path::Path) -> Yaml {
    let source = std::fs::read_to_string(path).expect("read YAML file");
    let docs = yaml_rust2::YamlLoader::load_from_str(&source)
        .unwrap_or_else(|err| panic!("{} is not valid YAML: {err}", path.display()));
    assert!(!docs.is_empty(), "{} is empty", path.display());
    docs.into_iter().next().expect("first YAML document")
}

fn load_workflow(name: &str) -> Yaml {
    load_yaml(&workflow_dir().join(name))
}

fn find<'a>(yaml: &'a Yaml, key: &str) -> Option<&'a Yaml> {
    yaml.as_hash()?.iter().find_map(|(k, v)| {
        (k.as_str() == Some(key) || *k == Yaml::Boolean(true) && key == "on").then_some(v)
    })
}

fn get<'a>(yaml: &'a Yaml, key: &str) -> &'a Yaml {
    find(yaml, key).unwrap_or_else(|| panic!("expected key `{key}` in YAML map"))
}

fn job_contents_permission(job: &Yaml) -> Option<&str> {
    find(job, "permissions")
        .and_then(|permissions| find(permissions, "contents"))
        .and_then(Yaml::as_str)
}

#[test]
fn validation_workflows_grant_only_read_permissions() {
    for name in ["pr-ci.yml", "push-ci.yml"] {
        let workflow = load_workflow(name);
        let permissions = get(&workflow, "permissions");
        assert_eq!(
            get(permissions, "contents").as_str(),
            Some("read"),
            "{name} must grant only contents: read at workflow level"
        );
        for (job_name, job) in get(&workflow, "jobs")
            .as_hash()
            .expect("jobs must be a mapping")
        {
            assert_ne!(
                job_contents_permission(job),
                Some("write"),
                "job {job_name:?} in {name} must not receive contents: write; \
                 validation pipelines never publish"
            );
        }
    }
}

#[test]
fn release_workflow_grants_write_only_to_the_publish_job() {
    let release = load_workflow("release.yml");
    assert_eq!(
        get(get(&release, "permissions"), "contents").as_str(),
        Some("read"),
        "release.yml must default to contents: read at workflow level"
    );
    let jobs = get(&release, "jobs");
    let publish = get(jobs, "publish");
    assert_eq!(
        job_contents_permission(publish),
        Some("write"),
        "the publish job is the only job allowed to hold contents: write"
    );
    for (job_name, job) in jobs.as_hash().expect("jobs must be a mapping") {
        let name = job_name.as_str().unwrap_or("<non-string job key>");
        if name == "publish" {
            continue;
        }
        assert_ne!(
            job_contents_permission(job),
            Some("write"),
            "job {name} must not receive contents: write; only publish may"
        );
    }
}

#[test]
fn validation_workflows_cancel_superseded_runs() {
    for name in ["pr-ci.yml", "push-ci.yml"] {
        let workflow = load_workflow(name);
        let concurrency = get(&workflow, "concurrency");
        // pr-ci.yml cancels unconditionally (true); push-ci.yml gates the
        // cancellation on the event with an expression so scheduled and
        // manual runs never cancel in-progress pushes. Both forms count as
        // enabled; a literal `false` would regress the policy.
        match get(concurrency, "cancel-in-progress") {
            Yaml::Boolean(true) => {}
            Yaml::String(expr) if expr.starts_with("${{") => {}
            other => panic!("{name} must enable concurrency.cancel-in-progress, got {other:?}"),
        }
    }
}

#[test]
fn pr_workflow_triggers_on_pull_requests_to_the_default_branch() {
    let pr = load_workflow("pr-ci.yml");
    let triggers = get(&pr, "on");
    let pull_request = get(triggers, "pull_request");
    let branches = get(pull_request, "branches")
        .as_vec()
        .expect("pull_request trigger must list branches");
    assert!(
        branches
            .iter()
            .any(|branch| branch.as_str() == Some("Singh")),
        "PR CI must gate merges into the default branch `Singh`, got {branches:?}"
    );
}

#[test]
fn push_workflow_triggers_on_branch_pushes_not_tags() {
    let push = load_workflow("push-ci.yml");
    let triggers = get(&push, "on");
    let push_trigger = get(triggers, "push");
    let branches = get(push_trigger, "branches")
        .as_vec()
        .expect("push trigger must list branches");
    assert!(
        branches
            .iter()
            .any(|branch| branch.as_str() == Some("Singh")),
        "push CI must validate the default branch `Singh`, got {branches:?}"
    );
    assert!(
        find(push_trigger, "tags").is_none(),
        "push CI must not run on tag pushes; publishing belongs to release.yml"
    );
}

#[test]
fn push_workflow_keeps_nightly_audit_and_manual_dispatch() {
    let push = load_workflow("push-ci.yml");
    let triggers = get(&push, "on");
    let schedule = get(triggers, "schedule")
        .as_vec()
        .unwrap_or_else(|| panic!("push-ci.yml must keep a `schedule` trigger"));
    assert!(
        schedule.iter().any(|entry| get(entry, "cron")
            .as_str()
            .is_some_and(|cron| cron.split_whitespace().count() == 5)),
        "schedule trigger must use a 5-field cron expression"
    );
    assert!(
        find(triggers, "workflow_dispatch").is_some(),
        "push-ci.yml must keep a workflow_dispatch trigger"
    );
}

#[test]
fn all_workflows_pin_third_party_actions_to_full_shas() {
    let mut pinned = 0;
    for path in workflow_files() {
        let workflow = load_yaml(&path);
        for (_, job) in get(&workflow, "jobs")
            .as_hash()
            .expect("jobs must be a mapping")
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
                    "`uses: {uses}` in {} must pin a full 40-hex commit SHA, got `{version}`",
                    path.display()
                );
                pinned += 1;
            }
        }
    }
    assert!(
        pinned >= 3,
        "expected several pinned actions across the workflows, found {pinned}"
    );
}

#[test]
fn release_workflow_build_matrix_is_linux_x86_64_only() {
    let release = load_workflow("release.yml");
    let jobs = get(&release, "jobs");
    let build = get(jobs, "build");
    // The build job no longer uses a matrix; it builds a single target.
    // Verify there is no strategy.matrix on the build job.
    let strategy = find(build, "strategy");
    assert!(
        strategy.is_none() || find(strategy.unwrap(), "matrix").is_none(),
        "build job must not have a strategy.matrix; it builds x86_64-unknown-linux-gnu only"
    );
    // Verify the target is set via env
    let env = get(build, "env");
    let target = get(env, "TARGET")
        .as_str()
        .expect("TARGET must be a string");
    assert_eq!(
        target, "x86_64-unknown-linux-gnu",
        "release build target must be x86_64-unknown-linux-gnu"
    );
    // Verify the build job's runs-on is ubuntu-latest (not a matrix)
    let runs_on = get(build, "runs-on")
        .as_str()
        .expect("runs-on must be a string");
    assert_eq!(
        runs_on, "ubuntu-latest",
        "build job must run on ubuntu-latest only"
    );
    // Verify the rust-toolchain step targets only x86_64-unknown-linux-gnu
    let steps = get(build, "steps").as_vec().expect("steps must be a list");
    let toolchain_step = steps
        .iter()
        .find(|step| {
            find(step, "uses").and_then(Yaml::as_str)
                == Some("dtolnay/rust-toolchain@39008827e6b4319a349e9a42dfc90579dd25f1ca")
        })
        .expect("rust-toolchain step must exist");
    let targets = find(toolchain_step, "with")
        .and_then(|w| find(w, "targets"))
        .and_then(Yaml::as_str);
    assert_eq!(
        targets,
        Some("x86_64-unknown-linux-gnu"),
        "rust-toolchain step must target only x86_64-unknown-linux-gnu"
    );
}

#[test]
fn release_workflow_publishes_only_for_valid_version_tags() {
    let release = load_workflow("release.yml");
    let publish = get(get(&release, "jobs"), "publish");
    let publish_if = find(publish, "if")
        .and_then(Yaml::as_str)
        .expect("the publish job must be gated by an `if` condition");
    assert!(
        publish_if.contains("is-tag == 'true'"),
        "publishing must be gated on the version job's tag-push output so \
         workflow_dispatch dry runs never publish, got: {publish_if}"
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

#[test]
fn release_workflow_publishes_raw_binary_not_archives() {
    let release = load_workflow("release.yml");
    let jobs = get(&release, "jobs");

    // Build job should not create tar.gz or zip
    let build = get(jobs, "build");
    let steps = get(build, "steps").as_vec().expect("steps must be a list");
    for step in steps {
        let run = find(step, "run").and_then(Yaml::as_str).unwrap_or("");
        assert!(
            !run.contains("tar -czf") && !run.contains("tar.gz") && !run.contains(".zip"),
            "build job must not create tar.gz or zip archives, found in step: {run}"
        );
    }

    // Bundle job should verify single binary checksum (not two archives)
    let bundle = get(jobs, "bundle");
    let bundle_steps = get(bundle, "steps").as_vec().expect("steps must be a list");
    let mut found_single_checksum = false;
    for step in bundle_steps {
        let run = find(step, "run").and_then(Yaml::as_str).unwrap_or("");
        if run.contains("expected=1") || run.contains("Expected 1") {
            found_single_checksum = true;
        }
        // Should not verify archive contents
        assert!(
            !run.contains("tar -tzf") && !run.contains("unzip -l"),
            "bundle job must not verify archive contents, found in step: {run}"
        );
    }
    assert!(
        found_single_checksum,
        "bundle job must verify single binary checksum"
    );

    // Publish job should upload raw binary + SHA256SUMS (not archives)
    let publish = get(jobs, "publish");
    let publish_steps = get(publish, "steps")
        .as_vec()
        .expect("steps must be a list");
    let mut found_raw_upload = false;
    for step in publish_steps {
        let run = find(step, "run").and_then(Yaml::as_str).unwrap_or("");
        if run.contains("gh release upload") {
            assert!(
                run.contains("x86_64-unknown-linux-gnu")
                    && !run.contains(".tar.gz")
                    && !run.contains(".zip"),
                "publish job must upload raw binary, not archives: {run}"
            );
            found_raw_upload = true;
        }
    }
    assert!(found_raw_upload, "publish job must upload raw binary asset");

    // Verify no archive asset names in expected asset verification
    for step in publish_steps {
        let run = find(step, "run").and_then(Yaml::as_str).unwrap_or("");
        // Only flag if the step explicitly expects archive assets (not error messages or grep patterns)
        if run.contains("Expected 2") || run.contains("expected=2") {
            panic!("publish job must not expect two archive assets: {run}");
        }
        // Check for explicit archive asset expectations in expected asset list
        // (not in error messages or grep patterns that verify absence)
        if (run.contains("expected=") || run.contains("Expected"))
            && (run.contains(".tar.gz") || run.contains(".zip"))
            && !run.contains("grep -Eiq")
            && !run.contains("error::")
        {
            panic!("publish job must not expect archive assets in expected list: {run}");
        }
    }
}

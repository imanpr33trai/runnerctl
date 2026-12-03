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

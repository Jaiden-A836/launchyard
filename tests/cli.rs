//! End-to-end tests of the `launchyard` binary.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn launchyard(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_launchyard"))
        .args(args)
        .env_remove("LAUNCHYARD_PACK")
        .env_remove("LAUNCHYARD_REGISTRY")
        .output()
        .expect("the binary starts")
}

fn json(args: &[&str]) -> (Value, i32) {
    let mut full = vec!["--json"];
    full.extend_from_slice(args);
    let output = launchyard(&full);
    let text = String::from_utf8_lossy(&output.stdout);
    let value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"));
    (value, output.status.code().expect("exit code"))
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

#[test]
fn list_describes_every_genre() {
    let (value, code) = json(&["list"]);
    assert_eq!(code, 0);
    assert_eq!(value["ok"], true);
    for genre in ["arcade", "workflow", "utility"] {
        assert!(value["data"][genre]["slots"].is_object(), "{genre} missing");
    }
    let (single, _) = json(&["list", "--genre", "utility"]);
    assert_eq!(single["data"].as_object().expect("object").len(), 1);
}

#[test]
fn unknown_genres_are_invalid_input() {
    let (value, code) = json(&["list", "--genre", "nope"]);
    assert_eq!(code, 2);
    assert_eq!(value["ok"], false);
    let out = tempfile::tempdir().expect("tempdir");
    let (_, code) = json(&[
        "generate",
        "--genre",
        "nope",
        "--yes",
        "--out",
        path_str(out.path()),
    ]);
    assert_eq!(code, 2);
}

#[test]
fn generate_creates_unique_verified_projects() {
    let out = tempfile::tempdir().expect("tempdir");
    let dir = path_str(out.path());
    let (first, code) = json(&[
        "generate", "--genre", "utility", "--count", "4", "--yes", "--out", dir,
    ]);
    assert_eq!(code, 0, "{first}");
    assert_eq!(
        first["data"]["projects"].as_array().expect("array").len(),
        4
    );

    // A second identical request must still produce all-new names and code.
    let (second, code) = json(&[
        "generate", "--genre", "utility", "--count", "4", "--yes", "--out", dir,
    ]);
    assert_eq!(code, 0, "{second}");

    let (verified, code) = json(&["verify", dir]);
    assert_eq!(code, 0, "{verified}");
    assert_eq!(verified["data"]["projects"], 8);

    let entries = fs::read_dir(out.path())
        .expect("readable")
        .flatten()
        .filter(|e| e.path().join("launchyard.json").is_file())
        .count();
    assert_eq!(entries, 8);
}

#[test]
fn verify_fails_after_a_project_is_edited() {
    let out = tempfile::tempdir().expect("tempdir");
    let dir = path_str(out.path());
    let (value, _) = json(&[
        "generate", "--genre", "workflow", "--count", "1", "--yes", "--out", dir,
    ]);
    let project = value["data"]["projects"][0]["path"]
        .as_str()
        .expect("path")
        .to_owned();
    let lib = Path::new(&project).join("README.md");
    let text = fs::read_to_string(&lib).expect("readable");
    fs::write(&lib, format!("{text}\n// local change\n")).expect("writable");
    let (result, code) = json(&["verify", dir]);
    assert_eq!(code, 3);
    assert_eq!(result["ok"], false);
}

#[test]
fn reserved_names_are_skipped_by_the_factory() {
    let out = tempfile::tempdir().expect("tempdir");
    let dir = path_str(out.path());
    let registry = out.path().join("names.json");
    let registry = path_str(&registry);

    let probe = tempfile::tempdir().expect("tempdir");
    let (first, _) = json(&[
        "generate",
        "--genre",
        "arcade",
        "--count",
        "1",
        "--yes",
        "--out",
        path_str(probe.path()),
    ]);
    let taken = first["data"]["projects"][0]["spec"]["slug"]
        .as_str()
        .expect("slug")
        .to_owned();

    let (_, code) = json(&["registry", "--registry", registry, "reserve", &taken]);
    assert_eq!(code, 0);
    let (second, code) = json(&[
        "generate",
        "--genre",
        "arcade",
        "--count",
        "1",
        "--yes",
        "--out",
        dir,
        "--registry",
        registry,
    ]);
    assert_eq!(code, 0);
    assert_ne!(
        second["data"]["projects"][0]["spec"]["slug"],
        taken.as_str()
    );
    let (listing, _) = json(&["registry", "--registry", registry, "list"]);
    assert_eq!(
        listing["data"]["entries"].as_array().expect("array").len(),
        2
    );
}

#[test]
fn check_reports_findings_with_exit_code_three() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("Cargo.toml"), "[package\n").expect("writable");
    let (value, code) = json(&["check", path_str(dir.path()), "--no-build", "--no-smoke"]);
    assert_eq!(code, 3);
    assert_eq!(value["data"]["passed"], false);
}

#[test]
fn scaffold_fills_gaps_and_keeps_existing_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\n",
    )
    .expect("writable");
    fs::write(dir.path().join("README.md"), "mine").expect("writable");
    let (value, code) = json(&[
        "scaffold",
        path_str(dir.path()),
        "--author",
        "Ada",
        "--description",
        "Demo.",
    ]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(
        fs::read_to_string(dir.path().join("README.md")).expect("readable"),
        "mine"
    );
    assert!(fs::read_to_string(dir.path().join("LICENSE"))
        .expect("readable")
        .contains("Ada"));
}

#[test]
fn convert_adds_a_desktop_shell_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo-tool\"\n",
    )
    .expect("writable");
    let (_, code) = json(&["convert", path_str(dir.path())]);
    assert_eq!(code, 0);
    assert!(dir.path().join("examples/desktop_shell.rs").is_file());
    let (_, code) = json(&["convert", path_str(dir.path())]);
    assert_eq!(code, 2);
}

#[test]
fn ship_dry_run_changes_nothing_and_real_runs_need_confirmation() {
    let out = tempfile::tempdir().expect("tempdir");
    let (value, _) = json(&[
        "generate",
        "--genre",
        "arcade",
        "--count",
        "1",
        "--yes",
        "--out",
        path_str(out.path()),
    ]);
    let project = value["data"]["projects"][0]["path"]
        .as_str()
        .expect("path")
        .to_owned();

    let (dry, code) = json(&["ship", &project, "--dry-run"]);
    assert_eq!(code, 0, "{dry}");
    assert_eq!(dry["data"]["executed"], false);
    assert!(!Path::new(&project).join(".git").exists());
    let commands = dry["data"]["commands"].as_array().expect("array");
    assert!(commands.iter().any(|c| c
        .as_str()
        .is_some_and(|c| c.contains("gh repo create") && c.contains("--public"))));

    let (refused, code) = json(&["ship", &project]);
    assert_eq!(code, 2, "{refused}");
    assert!(!Path::new(&project).join(".git").exists());
}

#[test]
fn custom_packs_are_loaded_and_validated() {
    let pack = tempfile::tempdir().expect("tempdir");
    fs::write(
        pack.path().join("pack.json"),
        "{\"name\":\"empty\",\"version\":\"1\",\"genres\":{}}",
    )
    .expect("writable");
    let (value, code) = json(&["list", "--pack", path_str(pack.path())]);
    assert_eq!(code, 2, "{value}");
}

#[test]
fn bad_arguments_exit_with_code_two() {
    assert_eq!(launchyard(&["frobnicate"]).status.code(), Some(2));
    assert_eq!(
        launchyard(&["generate", "--count", "many"]).status.code(),
        Some(2)
    );
    assert_eq!(launchyard(&["--help"]).status.code(), Some(0));
    assert_eq!(launchyard(&["--version"]).status.code(), Some(0));
}

#[test]
fn dev_makes_numbered_throwaway_projects_and_cleans_up() {
    let out = tempfile::tempdir().expect("tempdir");
    let dir = path_str(out.path());
    let (made, code) = json(&[
        "dev",
        "--genre",
        "utility",
        "--count",
        "2",
        "--no-audit",
        "--keep",
        "--out",
        dir,
    ]);
    assert_eq!(code, 0, "{made}");
    for name in ["test1", "test2"] {
        let manifest =
            fs::read_to_string(out.path().join(name).join("launchyard.json")).expect("manifest");
        assert!(
            manifest.contains("\"throwaway\": true"),
            "{name} is not marked as throwaway"
        );
    }
    assert!(
        !out.path().join(".launchyard").exists(),
        "throwaway runs must not keep a registry"
    );

    let (more, _) = json(&[
        "dev",
        "--genre",
        "arcade",
        "--no-audit",
        "--keep",
        "--out",
        dir,
    ]);
    assert_eq!(more["data"]["projects"][0]["name"], "test3");

    let (refused, code) = json(&["ship", "--dry-run", path_str(&out.path().join("test1"))]);
    assert_eq!(code, 2, "{refused}");
    assert!(refused["summary"]
        .as_str()
        .expect("summary")
        .contains("throwaway"));

    let (cleaned, code) = json(&["dev", "--clean", "--out", dir]);
    assert_eq!(code, 0);
    assert_eq!(
        cleaned["data"]["removed"].as_array().expect("array").len(),
        3
    );
}

#[test]
fn dev_without_keep_leaves_nothing_behind() {
    let out = tempfile::tempdir().expect("tempdir");
    let folder = out.path().join("scratch");
    let (made, code) = json(&[
        "dev",
        "--genre",
        "utility",
        "--no-audit",
        "--out",
        path_str(&folder),
    ]);
    assert_eq!(code, 0, "{made}");
    assert!(!folder.exists());
}

#[test]
fn docs_builds_a_page_from_the_readme() {
    let out = tempfile::tempdir().expect("tempdir");
    let dir = path_str(out.path());
    let (made, _) = json(&[
        "generate", "--genre", "workflow", "--count", "1", "--yes", "--out", dir,
    ]);
    let project = made["data"]["projects"][0]["path"]
        .as_str()
        .expect("path")
        .to_owned();
    let page = Path::new(&project).join("docs").join("index.html");
    assert!(page.is_file(), "generated projects ship a docs page");
    fs::remove_file(&page).expect("remove");
    let (written, code) = json(&["docs", &project]);
    assert_eq!(code, 0, "{written}");
    let html = fs::read_to_string(&page).expect("page");
    assert!(html.contains("<table>") && !html.contains("<script"));
    let (kept, _) = json(&["docs", &project]);
    assert_eq!(kept["data"]["written"], false);
}

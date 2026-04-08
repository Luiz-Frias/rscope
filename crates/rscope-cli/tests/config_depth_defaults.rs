use std::fs;
use std::process::Command;

use tempfile::tempdir;

#[test]
fn map_uses_depth_from_project_config_when_flag_is_omitted() {
    let project = tempdir().expect("tempdir");
    fs::write(
        project.path().join(".rscope.toml"),
        "[defaults]\ndepth = 7\n",
    )
    .expect("write config");
    fs::create_dir_all(project.path().join("app")).expect("mkdir");
    fs::write(
        project.path().join("app/main.py"),
        "def main():\n    return 1\n",
    )
    .expect("write source");

    let output = Command::new(env!("CARGO_BIN_EXE_rscope"))
        .arg("--root")
        .arg(project.path())
        .arg("map")
        .output()
        .expect("run rscope");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        stdout.contains("depth: 7"),
        "stdout did not contain configured depth:\n{stdout}"
    );
}

#[test]
fn map_honors_project_language_and_exclude_settings() {
    let project = tempdir().expect("tempdir");
    fs::write(
        project.path().join(".rscope.toml"),
        "[project]\nlanguages = [\"rust\"]\nexclude = [\"vendor\"]\n",
    )
    .expect("write config");
    fs::create_dir_all(project.path().join("src")).expect("mkdir src");
    fs::create_dir_all(project.path().join("vendor")).expect("mkdir vendor");
    fs::write(project.path().join("src/lib.rs"), "pub fn main() {}\n").expect("write rust");
    fs::write(
        project.path().join("src/helper.py"),
        "def helper():\n    return 1\n",
    )
    .expect("write python");
    fs::write(
        project.path().join("vendor/ignored.rs"),
        "pub fn ignored() {}\n",
    )
    .expect("write vendor rust");

    let output = Command::new(env!("CARGO_BIN_EXE_rscope"))
        .arg("--root")
        .arg(project.path())
        .arg("map")
        .output()
        .expect("run rscope");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        stdout.contains("src/lib.rs"),
        "expected rust file in map:\n{stdout}"
    );
    assert!(
        !stdout.contains("helper.py"),
        "python file should be filtered:\n{stdout}"
    );
    assert!(
        !stdout.contains("vendor"),
        "excluded vendor directory should be filtered:\n{stdout}"
    );
}

#[test]
fn calls_honors_project_noise_filter() {
    let project = tempdir().expect("tempdir");
    fs::write(
        project.path().join(".rscope.toml"),
        "[filter]\nnoise = [\"internal_helper\"]\n",
    )
    .expect("write config");
    fs::create_dir_all(project.path().join("src")).expect("mkdir src");
    fs::write(
        project.path().join("src/lib.rs"),
        r#"
pub fn entry() {
    internal_helper();
    keep_me();
}

fn internal_helper() {}
fn keep_me() {}
"#,
    )
    .expect("write source");

    let output = Command::new(env!("CARGO_BIN_EXE_rscope"))
        .arg("--root")
        .arg(project.path())
        .arg("calls")
        .arg("--fn")
        .arg("entry")
        .arg("--file")
        .arg("src/lib.rs")
        .output()
        .expect("run rscope");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        stdout.contains("keep_me"),
        "expected keep_me in calls output:\n{stdout}"
    );
    assert!(
        !stdout.contains("internal_helper"),
        "configured noise helper should be filtered:\n{stdout}"
    );
}

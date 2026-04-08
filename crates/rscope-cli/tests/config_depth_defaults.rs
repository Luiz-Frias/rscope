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

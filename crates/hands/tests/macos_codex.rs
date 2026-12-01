#![cfg(target_os = "macos")]

use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

#[test]
fn detects_standalone_codex_with_a_finder_path() {
    let home = std::env::temp_dir().join(format!("openhud-codex-home-{}", std::process::id()));
    let local_bin = home.join(".local/bin");
    fs::create_dir_all(&local_bin).unwrap();
    let codex = local_bin.join("codex");
    symlink("/usr/bin/true", &codex).unwrap();

    let status = || {
        let output = Command::new(env!("CARGO_BIN_EXE_openhud"))
            .args(["agents", "--json"])
            .env("HOME", &home)
            .env("CODEX_HOME", home.join(".codex"))
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .output()
            .unwrap();
        assert!(output.status.success());
        let agents: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        agents.into_iter().find(|agent| agent["id"] == "codex").unwrap()["status"].clone()
    };

    assert_eq!(status(), "off");
    fs::remove_file(codex).unwrap();
    assert_eq!(status(), "missing");
    fs::remove_dir_all(home).unwrap();
}

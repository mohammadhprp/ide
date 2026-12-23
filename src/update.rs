//! Download only. Never unpack or execute a release in the background.
use crate::tools::run;
use semver::Version;
use std::fs;
use std::path::Path;

const REPO: &str = "mohammadhprp/idea";

fn newer(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.strip_prefix('v')?).ok()?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    (v.pre.is_empty() && v > current).then_some(v)
}

fn fetch(url: &str, file: &Path) -> Result<(), String> {
    run(Path::new("/"), "/usr/bin/curl", &[
        "-q", "--proto", "=https", "-fsSL", "--max-time", "120",
        "--output", file.to_str().ok_or("Invalid download path")?, url,
    ])?;
    Ok(())
}

pub fn check() -> Result<String, String> {
    let home = std::env::var_os("HOME").ok_or("Missing home directory")?;
    let downloads = Path::new(&home).join("Downloads");
    let temp = tempfile::tempdir_in(&downloads).map_err(|e| e.to_string())?;
    let meta = temp.path().join("latest.json");
    fetch(&format!("https://api.github.com/repos/{REPO}/releases/latest"), &meta)?;
    let data: serde_json::Value = serde_json::from_slice(&fs::read(meta).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let tag = data["tag_name"].as_str().ok_or("Missing release tag")?;
    let Some(version) = newer(tag) else {
        return Ok("No newer stable release".into());
    };
    let name = format!("Idea-{version}.zip");
    let dest = downloads.join(&name);
    if dest.exists() {
        return Ok(format!("{name} already in Downloads"));
    }
    let base = format!("https://github.com/{REPO}/releases/download/{tag}");
    let archive = temp.path().join("Idea.zip");
    let checksum = temp.path().join("Idea.zip.sha256");
    fetch(&format!("{base}/Idea.zip.sha256"), &checksum)?;
    fetch(&format!("{base}/Idea.zip"), &archive)?;
    let expected = fs::read_to_string(checksum).map_err(|e| e.to_string())?;
    let actual = run(temp.path(), "/usr/bin/shasum", &["-a", "256", "Idea.zip"])?;
    if actual.split_whitespace().next() != expected.split_whitespace().next() {
        return Err("Update checksum mismatch".into());
    }
    fs::hard_link(archive, dest).map_err(|e| e.to_string())?;
    Ok(format!("Downloaded {name} to Downloads"))
}

#[test]
fn ignores_old_or_unstable_tags() {
    assert!(newer("v0.0.1").is_none());
    assert!(newer("v999.0.0-beta.1").is_none());
    assert!(newer("v999.0.0").is_some());
    assert!(newer("v../bad").is_none());
}

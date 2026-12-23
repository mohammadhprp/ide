//! Stage an update on the installed app's filesystem. Only an explicit user
//! action starts the bundled installer, after the editor checks for changes.
use crate::tools::run;
use semver::Version;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const REPO: &str = "mohammadhprp/ide";
const ID: &str = "com.github.mohammadhprp.ide";
const ROOT: &str = "/";

pub struct Ready {
    pub version: Version,
    installed: PathBuf,
    staging: tempfile::TempDir,
}

impl Ready {
    pub fn install(&self, reopen: Option<&Path>) -> Result<(), String> {
        let mut command = Command::new("/bin/bash");
        command
            .env_remove("BASH_ENV")
            .env_remove("ENV")
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .arg("-c")
            .arg(include_str!("../scripts/install-update.sh"))
            .arg("ide-update")
            .arg(std::process::id().to_string())
            .arg(&self.installed)
            .arg(self.staging.path())
            .current_dir(ROOT)
            .stdin(Stdio::null());
        if let Some(path) = reopen {
            command.arg(path);
        }
        command
            .spawn()
            .map_err(|e| format!("Cannot start installer: {e}"))?;
        // The helper owns staging from now on. Do not drop the TempDir.
        std::process::exit(0)
    }
}

fn newer(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.strip_prefix('v')?).ok()?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    (v.pre.is_empty() && v.build.is_empty() && v > current).then_some(v)
}

fn installed_app(exe: &Path) -> Result<PathBuf, String> {
    let app = exe.ancestors().nth(3).ok_or("Missing app bundle")?;
    if !exe.ends_with("ide.app/Contents/MacOS/ide") || !app.is_absolute() {
        return Err("Run the packaged ide.app to update".into());
    }
    Ok(app.to_owned())
}

fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| "Unsupported path encoding".into())
}

fn curl(url: &str, file: &Path) -> Result<(), String> {
    run(
        Path::new(ROOT),
        "/usr/bin/curl",
        &[
            "-q",
            "--proto",
            "=https",
            "-fsSL",
            "--max-time",
            "120",
            "--output",
            path_str(file)?,
            url,
        ],
    )?;
    Ok(())
}

fn latest(dir: &Path) -> Result<(Value, bool), String> {
    let endpoint = format!("repos/{REPO}/releases/latest");
    let file = dir.join("release.json");
    let private = curl(&format!("https://api.github.com/{endpoint}"), &file).is_err();
    let json = if private {
        run(
            Path::new(ROOT),
            "gh",
            &["api", "--hostname", "github.com", &endpoint],
        )
        .map_err(|_| "No accessible release. Check connection or gh login.")?
    } else {
        fs::read_to_string(file).map_err(|e| e.to_string())?
    };
    let data = serde_json::from_str(&json).map_err(|_| "Invalid release metadata")?;
    Ok((data, private))
}

fn digest(data: &Value) -> Result<&str, String> {
    data["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|asset| asset["name"] == "ide.zip")
        .and_then(|asset| asset["digest"].as_str())
        .and_then(|hash| hash.strip_prefix("sha256:"))
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| "Missing release digest".into())
}

fn verify(dir: &Path, expected: &str) -> Result<(), String> {
    let checksum = fs::read_to_string(dir.join("ide.zip.sha256")).map_err(|e| e.to_string())?;
    let actual = run(dir, "/usr/bin/shasum", &["-a", "256", "ide.zip"])?;
    if actual.split_whitespace().next() != Some(expected)
        || checksum.split_whitespace().next() != Some(expected)
    {
        return Err("Update checksum mismatch".into());
    }
    Ok(())
}

fn validate(app: &Path, version: &Version) -> Result<(), String> {
    let plist = app.join("Contents/Info.plist");
    let version = version.to_string();
    for (field, expected) in [
        ("CFBundleIdentifier", ID),
        ("CFBundleExecutable", "ide"),
        ("CFBundleVersion", version.as_str()),
        ("CFBundleShortVersionString", version.as_str()),
    ] {
        let value = run(
            app,
            "/usr/bin/plutil",
            &["-extract", field, "raw", "-o", "-", path_str(&plist)?],
        )?;
        if value.trim() != expected {
            return Err(format!("Unexpected {field} in update"));
        }
    }
    for file in ["Contents/MacOS/ide", "Contents/MacOS/ide-update"] {
        let path = app.join(file);
        if !path.is_file() || path.is_symlink() {
            return Err("Incomplete update".into());
        }
    }
    run(
        app,
        "/usr/bin/codesign",
        &["--verify", "--deep", "--strict", path_str(app)?],
    )?;
    Ok(())
}

pub fn check() -> Result<Option<Ready>, String> {
    let installed = installed_app(&std::env::current_exe().map_err(|e| e.to_string())?)?;
    let metadata = tempfile::tempdir().map_err(|e| e.to_string())?;
    let (release, private) = latest(metadata.path())?;
    let tag = release["tag_name"].as_str().ok_or("Missing release tag")?;
    let Some(version) = newer(tag) else {
        return Ok(None);
    };
    let expected = digest(&release)?;
    let parent = installed.parent().ok_or("Missing app directory")?;
    let staging = tempfile::Builder::new()
        .prefix(".ide-update-")
        .tempdir_in(parent)
        .map_err(|_| "Move ide.app to a writable Applications folder")?;
    let dir = staging.path();
    if private {
        run(
            dir,
            "gh",
            &[
                "release",
                "download",
                tag,
                "--repo",
                "github.com/mohammadhprp/ide",
                "--pattern",
                "ide.zip",
                "--pattern",
                "ide.zip.sha256",
            ],
        )?;
    } else {
        for name in ["ide.zip.sha256", "ide.zip"] {
            curl(
                &format!("https://github.com/{REPO}/releases/download/{tag}/{name}"),
                &dir.join(name),
            )?;
        }
    }
    verify(dir, expected)?;
    fs::copy(
        installed.join("Contents/MacOS/ide-update"),
        dir.join("swap"),
    )
    .map_err(|e| e.to_string())?;
    run(dir, "/usr/bin/ditto", &["-x", "-k", "ide.zip", "unpacked"])?;
    let app = dir.join("unpacked/ide.app");
    if app.is_symlink() || !app.is_dir() {
        return Err("Invalid app bundle".into());
    }
    validate(&app, &version)?;
    Ok(Some(Ready {
        version,
        installed,
        staging,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_new_stable_tags() {
        for tag in ["v0.0.1", "v999.0.0-beta.1", "v../bad", "v999.0.0+build"] {
            assert!(newer(tag).is_none());
        }
        assert!(newer("v999.0.0").is_some());
    }

    #[test]
    fn only_replace_the_packaged_app() {
        assert!(installed_app(Path::new("/tmp/target/release/ide")).is_err());
        assert!(installed_app(Path::new("/Applications/other.app/Contents/MacOS/ide")).is_err());
        assert_eq!(
            installed_app(Path::new("/Apps With Spaces/ide.app/Contents/MacOS/ide")).unwrap(),
            Path::new("/Apps With Spaces/ide.app")
        );
    }

    #[test]
    fn require_digest_for_the_correct_asset() {
        let mut data =
            json!({"assets":[{"name":"other.zip","digest":format!("sha256:{}", "a".repeat(64))}]});
        assert!(digest(&data).is_err());
        data["assets"][0]["name"] = json!("ide.zip");
        assert!(digest(&data).is_ok());
        data["assets"][0]["digest"] = json!("sha256:bad");
        assert!(digest(&data).is_err());
    }

    #[test]
    fn reject_modified_archive_or_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        fs::write(path.join("ide.zip"), "abc").unwrap();
        fs::write(path.join("ide.zip.sha256"), hash).unwrap();
        verify(path, hash).unwrap();
        fs::write(path.join("ide.zip"), "bad").unwrap();
        assert!(verify(path, hash).is_err());
        fs::write(path.join("ide.zip"), "abc").unwrap();
        fs::write(path.join("ide.zip.sha256"), "").unwrap();
        assert!(verify(path, hash).is_err());
    }
}

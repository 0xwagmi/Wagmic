//! Public releases only. Download to a user-selected file; never execute installers.
use reqwest::blocking::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    time::Duration,
};
use tauri_plugin_dialog::DialogExt;

const REPO: &str = "0xwagmi/Wagmify";
const MAX_SIZE: u64 = 512 * 1024 * 1024;
type Version = (u64, u64, u64);

#[derive(serde::Serialize)]
pub struct Update {
    version: String,
    url: String,
    notes: Vec<String>,
    installers: Vec<String>,
}

fn parse(tag: &str) -> Option<Version> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let v = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(v)
}

fn highlights(text: &str, version: &str) -> Vec<String> {
    let heading = format!("## [{version}]");
    text.lines()
        .skip_while(|line| !line.starts_with(&heading))
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.strip_prefix("- "))
        .filter(|line| !line.contains("](") && !line.contains("http") && !line.contains('|'))
        .filter(|line| cfg!(target_os = "macos") || !line.contains("macOS"))
        .map(|line| line.replace("**", "").replace('`', ""))
        .filter_map(|line| {
            let title = line
                .split_once(". ")
                .map_or(line.as_str(), |(title, _)| title);
            (!title.is_empty()
                && title.len() <= 110
                && !title.contains('[')
                && (line.contains(". ") || line.ends_with('.')))
            .then(|| title.trim_end_matches('.').to_owned())
        })
        .take(3)
        .collect()
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent("Wagmic")
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())
}

fn releases(client: &Client, suffix: &str) -> Result<Value, String> {
    let raw = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases{suffix}"
        ))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map_err(|_| "Could not reach GitHub. Check your connection and retry.")?;
    serde_json::from_str(&raw).map_err(|_| "Invalid release data.".into())
}

fn compatible(name: &str, os: &str, arch: &str) -> bool {
    if !["Wagmic_", "Wagmic-", "Wagmify_", "Wagmify-"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return false;
    }
    match (os, arch) {
        ("linux", "x86_64") => ["_amd64.deb", ".x86_64.rpm", "_amd64.AppImage"]
            .iter()
            .any(|ext| name.ends_with(ext)),
        ("windows", "x86_64") => name.ends_with("_x64-setup.exe"),
        ("macos", "aarch64" | "x86_64") => name.ends_with("_universal.dmg"),
        _ => false,
    }
}

fn assets(release: &Value) -> impl Iterator<Item = (&str, u64, &str)> {
    release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let name = a["name"].as_str()?;
            let size = a["size"].as_u64()?;
            let hash = a["digest"].as_str()?.strip_prefix("sha256:")?;
            (compatible(name, std::env::consts::OS, std::env::consts::ARCH)
                && (1..=MAX_SIZE).contains(&size)
                && hash.len() == 64
                && hash.bytes().all(|c| c.is_ascii_hexdigit()))
            .then_some((name, size, hash))
        })
}

fn newer(version: &str) -> bool {
    matches!((parse(version),parse(env!("CARGO_PKG_VERSION"))), (Some(v),Some(current)) if v>current && version==format!("{}.{}.{}",v.0,v.1,v.2))
}

pub fn check() -> Result<Option<Update>, String> {
    let client = client()?;
    // GitHub's latest endpoint omits the project's 0.x pre-releases.
    let list = releases(&client, "?per_page=10")?;
    let Some((version, release)) = list
        .as_array()
        .ok_or("Invalid release list")?
        .iter()
        .filter(|r| r["draft"] == false)
        .filter_map(|r| Some((r["tag_name"].as_str()?.strip_prefix('v')?, r)))
        .filter(|(v, _)| newer(v))
        .max_by_key(|(v, _)| parse(v))
    else {
        return Ok(None);
    };
    let notes = client
        .get(format!(
            "https://raw.githubusercontent.com/{REPO}/v{version}/CHANGELOG.md"
        ))
        .timeout(Duration::from_secs(5))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map(|text| highlights(&text, version))
        .unwrap_or_default();
    Ok(Some(Update {
        version: version.to_owned(),
        notes,
        url: format!("https://github.com/{REPO}/releases/tag/v{version}"),
        installers: assets(release)
            .map(|(name, _, _)| name.to_owned())
            .collect(),
    }))
}

fn save_verified(
    mut input: impl Read,
    path: &std::path::Path,
    size: u64,
    hash: &str,
) -> Result<(), String> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Invalid destination")?)
        .map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut count = 0;
    loop {
        let n = input
            .read(&mut buf)
            .map_err(|_| "Download interrupted. Try again.")?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > size {
            return Err("Unexpected installer size.".into());
        }
        digest.update(&buf[..n]);
        tmp.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    if count != size || format!("{:x}", digest.finalize()) != hash {
        return Err("Installer verification failed. Nothing was saved.".into());
    }
    tmp.persist_noclobber(path).map_err(|e| {
        format!(
            "Could not save installer. Choose a new filename. {}",
            e.error
        )
    })?;
    Ok(())
}

pub fn download(
    app: tauri::AppHandle,
    version: &str,
    name: &str,
) -> Result<Option<String>, String> {
    if !newer(version) {
        return Err("Invalid update version.".into());
    }
    let client = client()?;
    let release = releases(&client, &format!("/tags/v{version}"))?;
    let (_, size, hash) = assets(&release)
        .find(|(file, _, _)| *file == name)
        .ok_or("Installer not available. Check for updates again.")?;
    let ext = name.rsplit('.').next().unwrap();
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Wagmic installer", &[ext])
        .set_file_name(name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Choose a filename ending in .{ext}."));
    }
    if path.exists() {
        return Err("File already exists. Choose another name.".into());
    }
    let response = client
        .get(format!(
            "https://github.com/{REPO}/releases/download/v{version}/{name}"
        ))
        .timeout(Duration::from_secs(300))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Download failed. Check your connection or use GitHub.")?;
    save_verified(response, &path, size, hash)?;
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_assets() {
        assert!(parse("v0.1.10") > parse("0.1.9"));
        assert!(!newer("../9.0.0"));
        assert!(compatible("Wagmify_0.3.0_amd64.deb", "linux", "x86_64"));
        assert!(compatible("Wagmic_0.4.0_amd64.deb", "linux", "x86_64"));
        assert!(compatible(
            "Wagmic_0.3.0_universal.dmg",
            "macos",
            "aarch64"
        ));
        assert!(compatible(
            "Wagmic_0.3.0_x64-setup.exe",
            "windows",
            "x86_64"
        ));
        assert!(!compatible("Wagmic/../x_amd64.deb", "linux", "x86_64"));
        assert!(!compatible("Wagmic_0.3.0_amd64.deb", "linux", "aarch64"));
    }
    #[test]
    fn notes_only_from_matching_section() {
        let text = "## [1.0.0]\n- **New** controls.\n- [Link](https://example.org)\n## [0.1.0]\n- Older.\n";
        assert_eq!(highlights(text, "1.0.0"), ["New controls"]);
        assert!(highlights(text, "1.1.0").is_empty());
    }
    #[test]
    fn verified_only_and_no_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setup");
        let hash = format!("{:x}", Sha256::digest(b"abc"));
        assert!(save_verified(&b"bad"[..], &path, 3, &hash).is_err());
        assert!(save_verified(&b"abc"[..], &path, 2, &hash).is_err());
        assert!(!path.exists());
        save_verified(&b"abc"[..], &path, 3, &hash).unwrap();
        assert!(save_verified(&b"abc"[..], &path, 3, &hash).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"abc");
    }
}

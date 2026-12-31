use super::*;

fn release_json(tag: &str, name: &str, url: &str, digest: Option<&str>) -> String {
    let mut asset = serde_json::json!({ "name": name, "browser_download_url": url, "size": 1234 });
    if let Some(d) = digest {
        asset["digest"] = serde_json::json!(d);
    }
    serde_json::json!({ "tag_name": tag, "assets": [ { "name": "other.zip", "size": 1 }, asset ] }).to_string()
}

fn suite_url(name: &str) -> String {
    format!("https://github.com/{SUITE_REPO}/releases/download/v1.0.12/{name}")
}

#[test]
fn newer_release_with_launcher_asset_is_offered() {
    let hash = "AB".repeat(32);
    let json = release_json("v1.0.12", "ArtCraftStudio.exe", &suite_url("ArtCraftStudio.exe"), Some(&format!("sha256:{hash}")));
    let rel = parse_release(&json, "1.0.11", "ArtCraftStudio.exe").unwrap();
    assert_eq!(rel.version, "1.0.12");
    assert_eq!(rel.size, 1234);
    assert_eq!(rel.sha256.as_deref(), Some("ab".repeat(32).as_str()));
}

#[test]
fn same_or_older_release_is_not_offered() {
    let json = release_json("v1.0.11", "ArtCraftStudio.exe", &suite_url("ArtCraftStudio.exe"), None);
    assert_eq!(parse_release(&json, "1.0.11", "ArtCraftStudio.exe"), None);
    assert_eq!(parse_release(&json, "1.0.12", "ArtCraftStudio.exe"), None);
}

#[test]
fn release_without_launcher_asset_is_not_offered() {
    let json = release_json("v1.0.12", "ArtCraftStudio-macos.dmg", &suite_url("ArtCraftStudio-macos.dmg"), None);
    assert_eq!(parse_release(&json, "1.0.11", "ArtCraftStudio.exe"), None);
    assert_eq!(parse_release(&json, "1.0.11", ""), None);
}

#[test]
fn asset_outside_the_suite_releases_is_rejected() {
    let json = release_json("v1.0.12", "ArtCraftStudio.exe", "https://example.com/ArtCraftStudio.exe", None);
    assert_eq!(parse_release(&json, "1.0.11", "ArtCraftStudio.exe"), None);
    let other = "https://github.com/someone/else/releases/download/v1.0.12/ArtCraftStudio.exe";
    assert_eq!(parse_release(&release_json("v1.0.12", "ArtCraftStudio.exe", other, None), "1.0.11", "ArtCraftStudio.exe"), None);
}

#[test]
fn sha256_output_of_certutil_and_shasum() {
    let h = "0123456789abcdef".repeat(4);
    let certutil = format!("SHA256 hash of C:\\x\\ArtCraftStudio.exe:\r\n{h}\r\nCertUtil: -hashfile command completed successfully.\r\n");
    assert_eq!(parse_sha256_output(&certutil).as_deref(), Some(h.as_str()));
    let spaced: String = h.as_bytes().chunks(2).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join(" ");
    assert_eq!(parse_sha256_output(&format!("hash:\n{}\n", spaced.to_uppercase())).as_deref(), Some(h.as_str()));
    assert_eq!(parse_sha256_output(&format!("{h}  /tmp/ArtCraftStudio-macos-launcher.zip\n")).as_deref(), Some(h.as_str()));
    assert_eq!(parse_sha256_output("no hash here"), None);
}

#[test]
fn replace_binary_swaps_and_keeps_old_aside() {
    let dir = std::env::temp_dir().join(format!("artcraft_self_update_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("ArtCraftStudio.exe");
    let new = dir.join("new.bin");
    std::fs::write(&exe, b"old").unwrap();
    std::fs::write(&new, b"new").unwrap();
    replace_binary(&exe, &new).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"new");
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old");

    // A failed copy puts the previous binary back.
    std::fs::remove_file(old_path(&exe)).unwrap();
    assert!(replace_binary(&exe, &dir.join("missing.bin")).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"new");
    let _ = std::fs::remove_dir_all(&dir);
}

/// End to end on Windows: download (file:// URL), size and SHA-256 check, then swap the
/// binary of a process that is still running, which Windows allows by renaming it.
#[cfg(windows)]
#[test]
fn swaps_the_binary_of_a_running_process() {
    let dir = std::env::temp_dir().join(format!("artcraft_self_update_e2e_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let exe = dir.join("ArtCraftStudio.exe");
    std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
    let mut running = Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();

    let payload = dir.join("payload.bin");
    std::fs::write(&payload, b"new launcher build").unwrap();
    let mut rel = LauncherRelease {
        version: "9.9.9".into(),
        url: format!("file:///{}", payload.display().to_string().replace('\\', "/")),
        size: 18,
        sha256: Some("0".repeat(64)),
    };
    // A wrong hash is refused and leaves the running binary alone.
    assert!(download_and_swap(&rel, &exe, &dir.join("work")).unwrap_err().contains("SHA-256"));
    assert_ne!(std::fs::read(&exe).unwrap(), b"new launcher build");

    rel.sha256 = sha256_of(&payload);
    let target = download_and_swap(&rel, &exe, &dir.join("work")).unwrap();
    assert_eq!(target, exe);
    assert_eq!(std::fs::read(&exe).unwrap(), b"new launcher build");
    assert!(old_path(&exe).exists(), "the running binary is parked as .old");

    let _ = running.kill();
    let _ = running.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bundle_is_found_from_the_macos_binary_path() {
    let exe = Path::new("/Applications/ArtCraftStudio.app/Contents/MacOS/ArtCraftStudio");
    assert_eq!(bundle_of(exe), Some(PathBuf::from("/Applications/ArtCraftStudio.app")));
    assert_eq!(bundle_of(Path::new("/usr/local/bin/ArtCraftStudio")), None);
}

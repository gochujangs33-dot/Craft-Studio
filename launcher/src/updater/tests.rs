use super::{is_newer, pending_update, UpdateSource};

#[test]
fn batch_stays_active_until_install_validation_and_retains_errors() {
    let mut manager = super::UpdateManager::new(crate::apps::data_dir());
    manager.in_progress.extend(["a".to_owned(), "b".to_owned()]);
    manager.finish_update("a".into(), false, "missing executable".into());
    assert!(manager.is_updating("b"));
    assert!(!manager.is_updating("a"));
    manager.finish_update("b".into(), true, "installed".into());
    assert!(!manager.has_active_updates());
    assert_eq!(manager.overall_result(), Some((false, "missing executable".into())));
    assert_eq!(manager.overall_progress().unwrap().0, 1.0);
}

#[test]
fn my_github_update_wins_over_upstream() {
    let mine = Some((UpdateSource::Mine, "0.24.0".to_string()));
    assert_eq!(pending_update(Some("0.23.1"), Some("0.24.0"), Some("0.24.4")), mine);
    assert_eq!(pending_update(Some("0.23.1"), Some("0.24.0"), None), mine);
}

#[test]
fn upstream_update_only_when_newer_than_installed_and_mine() {
    let up = Some((UpdateSource::Upstream, "0.24.4".to_string()));
    // Nothing new on my GitHub, the original repository is ahead.
    assert_eq!(pending_update(Some("0.23.1"), Some("0.23.1"), Some("0.24.4")), up);
    // No entry in my version.json at all.
    assert_eq!(pending_update(Some("0.23.1"), None, Some("0.24.4")), up);
    // Already on the upstream version, or ahead of it.
    assert_eq!(pending_update(Some("0.24.4"), Some("0.23.1"), Some("0.24.4")), None);
    assert_eq!(pending_update(Some("0.25.0"), None, Some("0.24.4")), None);
}

#[test]
fn no_update_without_install_or_newer_version() {
    assert_eq!(pending_update(None, Some("1.0.0"), Some("2.0.0")), None);
    assert_eq!(pending_update(Some("1.0.0"), Some("1.0.0"), Some("1.0.0")), None);
    assert_eq!(pending_update(Some("1.0.0"), None, None), None);
}

#[test]
fn upstream_source_skips_suite_in_update_scripts() {
    let ps1 = super::scripts::UPDATE_SCRIPT_PS1;
    assert!(ps1.contains(r#"[ValidateSet("suite", "upstream")]"#));
    assert!(ps1.contains("if (-not $downloadUrl -and $useSuite) {"), "Tier 0 must skip version.json");
    assert!(ps1.contains("if (-not $downloadUrl -and $SuiteRepo -and $useSuite) {"), "suite releases must be skipped");
    let sh = super::scripts::UPDATE_SCRIPT_SH;
    assert!(sh.contains(r#"SOURCE="${6:-suite}""#));
    assert!(sh.contains(r#"if [ "$SOURCE" = "upstream" ]; then"#));
}

#[test]
fn version_comparison() {
    assert!(is_newer("0.25.1", "0.25.0"));
    assert!(is_newer("v1.10.0", "1.9.9"));
    assert!(is_newer("1.0.1", "1.0"));
    assert!(!is_newer("1.0.0", "1.0.0"));
    assert!(!is_newer("0.9.9", "v1.0.0"));
    assert!(!is_newer("1.0", "1.0.1"));
}

#[test]
fn embedded_update_script_has_no_tls_bypass() {
    let script = super::scripts::UPDATE_SCRIPT_PS1;
    assert!(!script.contains("curl.exe -k"));
    assert!(!script.contains("ServerCertificateValidationCallback = { $true }"));
    assert!(!script.contains("PROGRESS:$pct:"), "colon after $pct is parsed as a drive-qualified variable");
}

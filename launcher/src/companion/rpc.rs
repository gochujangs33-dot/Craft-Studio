//! Live control-RPC bridge to running Craft apps (open files, fill sheets, run CAD commands).

#[allow(unused_imports)]
use super::*;

/// One authenticated connection to a running Craft app's control server.
pub(crate) struct RpcSession {
    stream: std::net::TcpStream,
    reader: std::io::BufReader<std::net::TcpStream>,
    next_id: u64,
}

impl RpcSession {
    /// Connects to `app_id`'s fixed control port and authenticates with the install's token.
    /// Apps without auth answer "unknown method", which is fine.
    pub(crate) fn connect(app_id: &str) -> Option<Self> {
        use std::net::{SocketAddr, TcpStream};
        use std::time::Duration;
        let port = crate::apps::get_app_control_port(app_id)?;
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(4000)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));
        let reader = std::io::BufReader::new(stream.try_clone().ok()?);
        let mut s = Self { stream, reader, next_id: 1 };
        let _ = s.call("auth", serde_json::json!({ "token": crate::apps::control_token() }));
        Some(s)
    }

    /// Sends one request; `Ok(result)` when the app answers `"ok": true`, else its error text.
    pub(crate) fn call(&mut self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        use std::io::{BufRead, Write};
        let id = self.next_id;
        self.next_id += 1;
        let req = serde_json::json!({ "id": id, "method": method, "params": params });
        self.stream.write_all(format!("{req}\n").as_bytes()).map_err(|e| e.to_string())?;
        let mut line = String::new();
        self.reader.read_line(&mut line).map_err(|e| e.to_string())?;
        let resp: serde_json::Value = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
        if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            Ok(resp.get("result").cloned().unwrap_or(serde_json::Value::Null))
        } else {
            Err(resp.get("error").and_then(|e| e.as_str()).unwrap_or("request failed").to_string())
        }
    }

    /// Runs an engine command (`engine.execute`).
    pub(crate) fn exec(&mut self, command: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        let mut p = serde_json::json!({ "command": command });
        if !params.is_null() {
            p["params"] = params;
        }
        self.call("engine.execute", p)
    }
}

/// Comparable form of a document path: forward slashes, case-folded on Windows.
pub(crate) fn normalize_doc_path(p: &str) -> String {
    let s = p.replace('\\', "/");
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// One open PhotoCraft tab: its document path and whether it has undo history (user edits).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TabInfo {
    pub path: String,
    pub has_history: bool,
}

/// Which tabs to close after `target` was re-opened as the last tab (`tabs` includes it):
/// older tabs showing the same file, never the new one, and never a tab with undo history,
/// since closing it would throw away the user's unsaved edits. Highest index first, so
/// closing one does not shift the indices still to be closed.
pub(crate) fn stale_tabs_to_close(tabs: &[TabInfo], target: &str) -> Vec<usize> {
    let want = normalize_doc_path(target);
    let newest = tabs.len().saturating_sub(1);
    let mut out: Vec<usize> = tabs
        .iter()
        .enumerate()
        .filter(|(i, t)| *i != newest && !t.has_history && normalize_doc_path(&t.path) == want)
        .map(|(i, _)| i)
        .collect();
    out.reverse();
    out
}

/// Lists PhotoCraft's open tabs by activating each index in turn (the app has no list call).
fn photocraft_tabs(rpc: &mut RpcSession) -> Vec<TabInfo> {
    let mut tabs = Vec::new();
    for i in 0..64 {
        if rpc.exec("document.activate", serde_json::json!({ "document": i })).is_err() {
            break;
        }
        let Ok(doc) = rpc.exec("document.inspect", serde_json::Value::Null) else { break };
        tabs.push(TabInfo {
            path: doc.get("path").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            has_history: doc.get("canUndo").and_then(|v| v.as_bool()).unwrap_or(false),
        });
    }
    tabs
}

/// Shows the on-disk version of `file_path` in the running PhotoCraft.
///
/// The file is opened first (as a new tab); only if that succeeds are older tabs of the same
/// file closed, and tabs with unsaved edits are left alone. The previous code closed whatever
/// document was active before opening, so a failed open, or an unrelated active image, lost
/// the user's document. The absolute path is sent as is (PhotoCraft accepts it).
pub fn photocraft_live_reload_document(file_path: &Path) -> bool {
    let Some(mut rpc) = RpcSession::connect("photocraft") else {
        return false;
    };
    let target = file_path.to_string_lossy().replace('\\', "/");
    if rpc.call("app.open", serde_json::json!({ "path": target })).is_err() {
        return false;
    }

    let tabs = photocraft_tabs(&mut rpc);
    let closing = stale_tabs_to_close(&tabs, &target);
    for &i in &closing {
        if rpc.exec("document.activate", serde_json::json!({ "document": i })).is_ok() {
            let _ = rpc.exec("file.close", serde_json::Value::Null);
        }
    }
    // Leave the freshly opened tab (the last one) in front.
    let last = tabs.len().saturating_sub(1 + closing.len());
    let _ = rpc.exec("document.activate", serde_json::json!({ "document": last }));
    true
}

/// Sends one JSON-RPC request to a running Craft app's control port (no new process / window).
/// Returns the `result` value on success.
pub fn app_rpc_call(app_id: &str, method: &str, params: &serde_json::Value) -> Option<serde_json::Value> {
    RpcSession::connect(app_id)?.call(method, params.clone()).ok()
}

/// Opens a file inside the already running app instance via its control RPC.
pub fn live_open_via_rpc(app_id: &str, path: &Path) -> bool {
    let p = path.to_string_lossy().replace('\\', "/");
    app_rpc_call(app_id, "app.open", &serde_json::json!({ "path": p })).is_some()
}

pub(super) fn parse_csv_rows(csv: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for raw in csv.lines() {
        let mut cells = Vec::new();
        let mut cur = String::new();
        let mut in_q = false;
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if in_q && chars.peek() == Some(&'"') => {
                    cur.push('"');
                    chars.next();
                }
                '"' => in_q = !in_q,
                ',' if !in_q => cells.push(std::mem::take(&mut cur)),
                _ => cur.push(c),
            }
        }
        cells.push(cur);
        rows.push(cells);
    }
    rows
}

/// Writes CSV content straight into the sheet currently open in GridCraft (A1 origin).
pub fn gridcraft_live_fill_csv(csv: &str) -> bool {
    let rows = parse_csv_rows(csv.trim_start_matches('\u{feff}'));
    if rows.is_empty() {
        return false;
    }
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let values: Vec<Vec<serde_json::Value>> = rows
        .into_iter()
        .map(|r| {
            let mut out: Vec<serde_json::Value> = r
                .into_iter()
                .map(|c| {
                    let t = c.trim();
                    if t.is_empty() {
                        serde_json::Value::Null
                    } else if let Ok(n) = t.parse::<f64>() {
                        serde_json::json!(n)
                    } else {
                        serde_json::Value::String(c)
                    }
                })
                .collect();
            out.resize(width, serde_json::Value::Null);
            out
        })
        .collect();
    let params = serde_json::json!({
        "command": "range.setValues",
        "params": { "range": "A1", "values": values }
    });
    app_rpc_call("gridcraft", "engine.execute", &params).is_some()
}

/// Executes modeling commands directly in the active SolidCraft window via its live control RPC server
pub fn solidcraft_live_execute_commands(commands: &[serde_json::Value]) -> Result<String, String> {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let port = crate::apps::get_app_control_port("solidcraft").unwrap_or(49166);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300))
        .map_err(|e| format!("SolidCraft 제어 포트({port}) 연결 대기: {e}"))?;

    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));

    let mut token = crate::apps::control_token().to_string();
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let token_path = PathBuf::from(local_app_data)
            .join("SolidCraft")
            .join("control")
            .join(format!("{port}.token"));
        if let Ok(tok) = std::fs::read_to_string(&token_path) {
            let trimmed = tok.trim();
            if !trimmed.is_empty() {
                token = trimmed.to_string();
            }
        }
    }

    let payload = serde_json::json!({
        "token": token,
        "id": 1,
        "method": "engine.batch",
        "params": {
            "commands": commands
        }
    });

    let msg = format!("{}\n", serde_json::to_string(&payload).unwrap_or_default());
    stream.write_all(msg.as_bytes())
        .map_err(|e| format!("명령 전송 실패: {e}"))?;

    let Ok(stream_clone) = stream.try_clone() else {
        return Err("소켓 복제 실패".to_string());
    };
    let mut reader = BufReader::new(stream_clone);
    let mut line = String::new();
    reader.read_line(&mut line)
        .map_err(|e| format!("응답 수신 실패: {e}"))?;

    let parsed: serde_json::Value = serde_json::from_str(&line)
        .map_err(|e| format!("응답 파싱 실패 ({e}): {line}"))?;

    if parsed.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        let completed = parsed["result"]["completed"].as_u64().unwrap_or(1);
        let first_body = parsed["result"]["results"][0]["created_bodies"][0]
            .as_str()
            .unwrap_or("Body1");
        let feature_name = parsed["result"]["results"][0]["name"]
            .as_str()
            .unwrap_or("Feature");
        let ms = parsed["result"]["results"][0]["ms"].as_f64().unwrap_or(0.0);
        Ok(format!("{completed}개 피처 생성 완료: {feature_name} ({first_body}) [{ms:.1}ms]"))
    } else {
        let err = parsed["error"].as_str().unwrap_or("실행 오류");
        Err(err.to_string())
    }
}

pub(super) fn find_solidcraft_cli(saves_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(parent) = saves_dir.parent() {
        candidates.push(parent.join("apps").join("solidcraft").join("solidcraft-cli.exe"));
        candidates.push(parent.join("apps").join("solidcraft").join("solidcraft-cli"));
        if let Some(grand) = parent.parent() {
            candidates.push(grand.join("dist").join("apps").join("solidcraft").join("solidcraft-cli.exe"));
            candidates.push(grand.join("apps").join("solidcraft").join("solidcraft-cli.exe"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("apps").join("solidcraft").join("solidcraft-cli.exe"));
            candidates.push(parent.join("dist").join("apps").join("solidcraft").join("solidcraft-cli.exe"));
        }
    }
    candidates.push(PathBuf::from("dist/apps/solidcraft/solidcraft-cli.exe"));
    candidates.push(PathBuf::from("apps/solidcraft/solidcraft-cli.exe"));
    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(path: &str, has_history: bool) -> TabInfo {
        TabInfo { path: path.to_string(), has_history }
    }

    #[test]
    fn closes_only_clean_older_tabs_of_the_same_file() {
        let tabs = [
            tab("C:/w/a.png", false),     // 0: stale copy of target -> close
            tab("C:/w/b.png", false),     // 1: unrelated -> keep
            tab("C:\\W\\A.PNG", true),    // 2: same file but edited -> keep (unsaved work)
            tab("c:/w/a.png", false),     // 3: same file, other spelling -> close
            tab("C:/w/a.png", false),     // 4: the tab just opened -> keep
        ];
        let expected = if cfg!(windows) { vec![3, 0] } else { vec![0] };
        assert_eq!(stale_tabs_to_close(&tabs, "C:/w/a.png"), expected);
    }

    #[test]
    fn nothing_to_close_when_target_was_not_open() {
        let tabs = [tab("C:/w/b.png", false), tab("C:/w/a.png", false)];
        assert!(stale_tabs_to_close(&tabs, "C:/w/a.png").is_empty());
        assert!(stale_tabs_to_close(&[], "C:/w/a.png").is_empty());
    }

    /// Live check against a real PhotoCraft (Windows): starts it on its control port with a
    /// throwaway token, then verifies reload semantics. Not run by default.
    /// `cargo test --release live_photocraft_reload -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_photocraft_reload() {
        use std::process::Command;
        let tmp = std::env::temp_dir().join(format!("artcraft_pc_live_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let token = crate::apps::control_token().to_string();

        let exe = std::path::Path::new("../dist/apps/photocraft/photocraft.exe");
        // Same automation root the launcher passes: the SavedFiles base.
        let save_dir = tmp.join("SavedFiles").join("PhotoCraft");
        std::fs::create_dir_all(&save_dir).unwrap();
        let root = crate::apps::automation_root(&save_dir);
        let mut child = Command::new(exe)
            .args(["--control", "49152"])
            .env("PHOTOCRAFT_CONTROL_TOKEN", &token)
            .env("ARTCRAFT_CONTROL_TOKEN", &token)
            .env("PHOTOCRAFT_AUTOMATION_READ_ROOT", &root)
            .env("ARTCRAFT_AUTOMATION_READ_ROOT", &root)
            .env("PHOTOCRAFT_AUTOMATION_WRITE_ROOT", &root)
            .env("ARTCRAFT_AUTOMATION_WRITE_ROOT", &root)
            .spawn()
            .expect("start photocraft");
        let mut rpc = None;
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if let Some(r) = RpcSession::connect("photocraft") {
                rpc = Some(r);
                break;
            }
        }
        let mut rpc = rpc.expect("photocraft control port");

        let a = save_dir.join("a.png");
        let b = save_dir.join("b.png");
        image::RgbaImage::new(64, 64).save(&a).unwrap();
        image::RgbaImage::new(64, 64).save(&b).unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
        rpc.call("app.open", serde_json::json!({ "path": s(&a) })).unwrap();
        rpc.call("app.open", serde_json::json!({ "path": s(&b) })).unwrap();

        // 1. The companion rewrites a.png on disk; reload must show the new content and drop the
        //    stale a.png tab while keeping b.png.
        image::RgbaImage::new(32, 16).save(&a).unwrap();
        assert!(photocraft_live_reload_document(&a));
        let tabs = photocraft_tabs(&mut rpc);
        println!("after reload: {tabs:?}");
        if tabs.iter().any(|t| t.path.is_empty()) {
            let doc = rpc.exec("document.inspect", serde_json::Value::Null).unwrap();
            println!("inspect sample: path={:?} name={:?}", doc.get("path"), doc.get("name"));
        }
        assert_eq!(tabs.len(), 2);
        assert_eq!(normalize_doc_path(&tabs[0].path), normalize_doc_path(&s(&b)));
        assert_eq!(normalize_doc_path(&tabs[1].path), normalize_doc_path(&s(&a)));
        rpc.exec("document.activate", serde_json::json!({ "document": 1 })).unwrap();
        let doc = rpc.exec("document.inspect", serde_json::Value::Null).unwrap();
        assert_eq!((doc["width"].as_u64(), doc["height"].as_u64()), (Some(32), Some(16)), "new pixels shown");

        // 2. A failed open closes nothing.
        assert!(!photocraft_live_reload_document(&save_dir.join("missing.png")));
        assert_eq!(photocraft_tabs(&mut rpc).len(), 2, "no tab closed on failure");

        // 3. Automation is confined to SavedFiles: a file outside it is refused, and a reload of
        //    it changes nothing.
        let outside_dir = tmp.join("outside");
        std::fs::create_dir_all(&outside_dir).unwrap();
        let c = outside_dir.join("c.png");
        image::RgbaImage::new(8, 8).save(&c).unwrap();
        let refused = rpc.call("app.open", serde_json::json!({ "path": s(&c) }));
        println!("open outside SavedFiles -> {refused:?}");
        assert!(refused.is_err(), "file outside the automation root must be refused");
        assert!(!photocraft_live_reload_document(&c));
        assert_eq!(photocraft_tabs(&mut rpc).len(), 2, "outside reload changed no tabs");

        let _ = child.kill();
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

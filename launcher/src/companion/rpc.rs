//! Live control-RPC bridge to running Craft apps (open files, fill sheets, run CAD commands).

#[allow(unused_imports)]
use super::*;

// AI Execution & Image/Document Processing Engine
// ---------------------------------------------------------------------------

pub fn photocraft_live_reload_document(file_path: &Path) -> bool {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    // Only PhotoCraft's own port: 49154 / 49156 belong to FilmCraft / PdfCraft, and sending
    // them `file.close` would close the user's open document in the wrong app.
    let Some(port) = crate::apps::get_app_control_port("photocraft") else {
        return false;
    };
    let token = crate::apps::COMMON_CONTROL_TOKEN;

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1000)));

    let Ok(stream_clone) = stream.try_clone() else {
        return false;
    };
    let mut reader = BufReader::new(stream_clone);

    // 1. Authenticate with PhotoCraft control server
    let auth_msg = format!("{{\"id\":1,\"method\":\"auth\",\"params\":{{\"token\":\"{token}\"}}}}\n");
    if stream.write_all(auth_msg.as_bytes()).is_err() {
        return false;
    }
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || !line.contains("\"ok\":true") {
        return false;
    }

    // 2. Close current document tab so it can be re-opened cleanly
    let close_msg = "{\"id\":2,\"method\":\"engine.execute\",\"params\":{\"command\":\"file.close\"}}\n";
    let _ = stream.write_all(close_msg.as_bytes());
    line.clear();
    let _ = reader.read_line(&mut line);

    std::thread::sleep(Duration::from_millis(50));

    // 3. Format path relative to root
    let full_str = file_path.to_string_lossy().replace('\\', "/");
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let prefix1 = format!("{sys_drive}/");
    let prefix2 = format!("{}/", sys_drive.to_lowercase());
    let rel_path = full_str
        .strip_prefix(&prefix1)
        .or_else(|| full_str.strip_prefix(&prefix2))
        .or_else(|| full_str.strip_prefix("C:/"))
        .or_else(|| full_str.strip_prefix("c:/"))
        .unwrap_or(&full_str);

    // 4. Open updated document on canvas
    let open_msg = format!(
        "{}\n",
        serde_json::json!({"id": 3, "method": "app.open", "params": {"path": rel_path}})
    );
    if stream.write_all(open_msg.as_bytes()).is_err() {
        return false;
    }
    line.clear();
    if reader.read_line(&mut line).is_ok() && line.contains("\"ok\":true") {
        return true;
    }

    false
}

/// Sends one JSON-RPC request to a running Craft app's control port (no new process / window).
/// Returns the `result` value on success.
pub fn app_rpc_call(app_id: &str, method: &str, params: &serde_json::Value) -> Option<serde_json::Value> {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let port = crate::apps::get_app_control_port(app_id)?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(4000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();

    // Some apps require auth, others reply "unknown method" which is harmless
    let auth = serde_json::json!({"id": 1, "method": "auth", "params": {"token": crate::apps::COMMON_CONTROL_TOKEN}});
    stream.write_all(format!("{auth}\n").as_bytes()).ok()?;
    reader.read_line(&mut line).ok()?;

    let req = serde_json::json!({"id": 2, "method": method, "params": params});
    stream.write_all(format!("{req}\n").as_bytes()).ok()?;
    line.clear();
    reader.read_line(&mut line).ok()?;
    let resp: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        Some(resp.get("result").cloned().unwrap_or(serde_json::Value::Null))
    } else {
        None
    }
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

    let mut token = crate::apps::COMMON_CONTROL_TOKEN.to_string();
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

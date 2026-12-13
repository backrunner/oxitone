//! Native Rust MCP JSON-RPC 2.0 `stdio` proxy forwarding to the resident GPU daemon (`127.0.0.1:23766`).

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::schema::{
    default_models_dir, default_plugin_cache_dir, mcp_tools_schema, DEFAULT_DAEMON_HOST,
    DEFAULT_DAEMON_PORT, PLUGIN_ID, PLUGIN_VERSION, PROTOCOL_VERSION,
};

pub fn resolve_daemon_host_port(custom_url: Option<&str>) -> (String, u16) {
    let raw = custom_url
        .map(str::to_string)
        .or_else(|| std::env::var("OXITONE_ACE_DAEMON_URL").ok())
        .unwrap_or_default();
    let trimmed = raw.trim().trim_end_matches('/');
    if let Some(after_scheme) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    {
        let authority = after_scheme.split('/').next().unwrap_or("");
        if let Some((h, p)) = authority.rsplit_once(':') {
            if let Ok(port) = p.parse::<u16>() {
                return (h.to_string(), port);
            }
        }
        if !authority.is_empty() {
            return (authority.to_string(), DEFAULT_DAEMON_PORT);
        }
    }
    let host = std::env::var("OXITONE_ACE_HOST")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_DAEMON_HOST.to_string());
    let port = std::env::var("OXITONE_ACE_PORT")
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_DAEMON_PORT);
    (host, port)
}

pub fn http_request_json(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    body: Option<&Value>,
    timeout: Duration,
) -> Result<Value, String> {
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("connect {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let payload = body
        .map(|v| serde_json::to_vec(v).unwrap_or_default())
        .unwrap_or_default();
    let req_head = if method == "POST" {
        format!(
            "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            payload.len()
        )
    } else {
        format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")
    };
    stream
        .write_all(req_head.as_bytes())
        .and_then(|()| {
            if method == "POST" {
                stream.write_all(&payload)
            } else {
                Ok(())
            }
        })
        .map_err(|e| format!("write {addr}{path}: {e}"))?;

    let mut resp_bytes = Vec::new();
    stream
        .read_to_end(&mut resp_bytes)
        .map_err(|e| format!("read {addr}{path}: {e}"))?;
    let split = resp_bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response".to_string())?;
    let head = String::from_utf8_lossy(&resp_bytes[..split]);
    let ok_200 = head.lines().next().is_some_and(|l| l.contains(" 200 "));
    let json_val: Value = serde_json::from_slice(&resp_bytes[split + 4..])
        .map_err(|e| format!("Invalid daemon JSON: {e}"))?;
    if !ok_200 {
        let msg = json_val
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Daemon HTTP error");
        return Err(msg.to_string());
    }
    Ok(json_val)
}

pub fn ensure_daemon_running(
    host: &str,
    port: u16,
    models_dir: Option<&Path>,
) -> Result<(Value, bool), String> {
    if let Ok(h) = http_request_json(
        host,
        port,
        "GET",
        "/health",
        None,
        Duration::from_millis(800),
    ) {
        if h.get("ok").and_then(Value::as_bool) == Some(true) {
            return Ok((h, false));
        }
    }

    let cache_dir = default_plugin_cache_dir();
    let _ = std::fs::create_dir_all(&cache_dir);
    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(cache_dir.join("daemon.log"))
        .map_err(|e| format!("open daemon.log: {e}"))?;
    let log_err = log_file
        .try_clone()
        .map_err(|e| format!("clone daemon.log: {e}"))?;

    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let mdir = models_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(default_models_dir);
    Command::new(exe)
        .args([
            "daemon",
            "--host",
            host,
            "--port",
            &port.to_string(),
            "--models-dir",
            &mdir.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_err))
        .spawn()
        .map_err(|e| format!("spawn oxitone-acemusic-mlx daemon: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(150));
        if let Ok(h) = http_request_json(
            host,
            port,
            "GET",
            "/health",
            None,
            Duration::from_millis(800),
        ) {
            if h.get("ok").and_then(Value::as_bool) == Some(true) {
                return Ok((h, true));
            }
        }
    }
    Err(format!(
        "Timed out waiting for oxitone-acemusic-mlx daemon at http://{host}:{port}"
    ))
}

pub fn run_mcp_stdio_proxy(daemon_url: Option<&str>, models_dir: Option<&Path>) {
    let (host, port) = resolve_daemon_host_port(daemon_url);
    let mut daemon_ready = false;
    let mut active_tasks: HashSet<String> = HashSet::new();

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();

    for line_res in stdin.lock().lines() {
        let Ok(raw) = line_res else { break };
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let rpc_id = msg.get("id").cloned().filter(|v| !v.is_null());
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let Some(id_val) = rpc_id else {
            if method == "notifications/cancelled" && daemon_ready {
                for tid in active_tasks.drain() {
                    let _ = http_request_json(
                        &host,
                        port,
                        "POST",
                        "/tasks/cancel",
                        Some(&json!({ "taskId": tid })),
                        Duration::from_millis(1500),
                    );
                }
            }
            continue;
        };

        let reply = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": PLUGIN_ID, "version": PLUGIN_VERSION }
                }
            }),
            "ping" => json!({ "jsonrpc": "2.0", "id": id_val, "result": {} }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": { "tools": mcp_tools_schema() }
            }),
            "tools/call" => {
                if !daemon_ready {
                    if let Err(err) = ensure_daemon_running(&host, port, models_dir) {
                        let _ = writeln!(
                            stdout,
                            "{}",
                            json!({ "jsonrpc": "2.0", "id": id_val, "error": { "code": -32000, "message": err } })
                        );
                        let _ = stdout.flush();
                        continue;
                    }
                    daemon_ready = true;
                }
                let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
                handle_proxy_tool_call(&host, port, &id_val, &params, &mut active_tasks)
            }
            other => json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "error": { "code": -32601, "message": format!("Method not found: {other}") }
            }),
        };
        let _ = writeln!(stdout, "{reply}");
        let _ = stdout.flush();
    }

    if daemon_ready {
        for tid in active_tasks.drain() {
            let _ = http_request_json(
                &host,
                port,
                "POST",
                "/tasks/cancel",
                Some(&json!({ "taskId": tid })),
                Duration::from_millis(1500),
            );
        }
    }
}

fn handle_proxy_tool_call(
    host: &str,
    port: u16,
    id_val: &Value,
    params: &Value,
    active_tasks: &mut HashSet<String>,
) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let timeout = Duration::from_secs(30);

    let res = match name {
        "get_task_status" => {
            let tid = args.get("taskId").and_then(Value::as_str).unwrap_or("");
            let r = http_request_json(
                host,
                port,
                "POST",
                "/tasks/status",
                Some(&json!({ "taskId": tid })),
                timeout,
            );
            if let Ok(ref st) = r {
                if matches!(
                    st.get("status").and_then(Value::as_str),
                    Some("completed" | "failed" | "cancelled")
                ) {
                    active_tasks.remove(tid);
                }
            }
            r
        }
        "cancel_task" => {
            let tid = args.get("taskId").and_then(Value::as_str).unwrap_or("");
            active_tasks.remove(tid);
            http_request_json(
                host,
                port,
                "POST",
                "/tasks/cancel",
                Some(&json!({ "taskId": tid })),
                timeout,
            )
        }
        action => {
            let r = http_request_json(
                host,
                port,
                "POST",
                "/tasks/submit",
                Some(&json!({ "actionId": action, "arguments": args })),
                timeout,
            );
            if let Ok(ref started) = r {
                if let Some(tid) = started.get("taskId").and_then(Value::as_str) {
                    active_tasks.insert(tid.to_string());
                }
            }
            r
        }
    };

    match res {
        Ok(payload) => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "content": [{ "type": "text", "text": payload.to_string() }],
                "structuredContent": payload,
            }
        }),
        Err(err) => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": { "code": -32000, "message": err }
        }),
    }
}

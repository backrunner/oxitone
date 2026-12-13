//! Resident HTTP & Streamable MCP JSON-RPC 2.0 daemon (`127.0.0.1:23766`).

use std::path::PathBuf;
use std::sync::Arc;

use acemusic_mlx::{probe_hardware, resolve_flash_dir};
use serde_json::{json, Value};

use super::schema::{
    default_plugin_cache_dir, mcp_tools_schema, PLUGIN_ID, PLUGIN_VERSION, PROTOCOL_VERSION,
};
use super::task_queue::UnifiedTaskManager;

fn respond_json(req: tiny_http::Request, status: u16, body: &Value) {
    let data = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    let header = tiny_http::Header::from_bytes(
        &b"Content-Type"[..],
        &b"application/json; charset=utf-8"[..],
    )
    .unwrap();
    let resp = tiny_http::Response::from_data(data)
        .with_status_code(status)
        .with_header(header);
    let _ = req.respond(resp);
}

pub fn serve_daemon(host: &str, port: u16, models_dir: PathBuf, staging_dir: Option<PathBuf>) {
    let staging = staging_dir.unwrap_or_else(|| default_plugin_cache_dir().join("staging"));
    let mgr = UnifiedTaskManager::new(models_dir.clone(), staging, 900);
    let bind_addr = format!("{host}:{port}");
    let server = tiny_http::Server::http(&bind_addr).unwrap_or_else(|e| {
        panic!("Failed to bind oxitone-acemusic-mlx daemon on {bind_addr}: {e}")
    });
    eprintln!(
        "[oxitone-acemusic-mlx] Native Rust + Metal/C++20 daemon listening on http://{bind_addr} (/mcp ready)"
    );

    for mut req in server.incoming_requests() {
        let mgr_ref = Arc::clone(&mgr);
        let models_ref = models_dir.clone();
        std::thread::spawn(move || {
            let url_path = req.url().split('?').next().unwrap_or("/").to_string();
            if req.method() == &tiny_http::Method::Get && url_path.starts_with("/health") {
                let hw = probe_hardware().ok();
                let flash = resolve_flash_dir(Some(&models_ref), 4)
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned());
                let stems_ready = models_ref
                    .join("stems-mlx/anchor_4stem_fp16.safetensors")
                    .is_file()
                    && models_ref
                        .join("stems-mlx/mega_suno_fp16.safetensors")
                        .is_file();
                respond_json(
                    req,
                    200,
                    &json!({
                        "ok": true,
                        "service": PLUGIN_ID,
                        "engine": "pure-rust-metal-and-cpp20-libmlx",
                        "modelsDir": models_ref,
                        "flashDir": flash,
                        "stemsReady": stems_ready,
                        "hardware": hw,
                    }),
                );
                return;
            }

            if req.method() != &tiny_http::Method::Post {
                respond_json(req, 404, &json!({ "error": "Not found" }));
                return;
            }

            let mut body_bytes = Vec::new();
            if req.as_reader().read_to_end(&mut body_bytes).is_err() {
                respond_json(req, 400, &json!({ "error": "Failed to read request body" }));
                return;
            }
            let body: Value = if body_bytes.is_empty() {
                json!({})
            } else {
                match serde_json::from_slice(&body_bytes) {
                    Ok(v) => v,
                    Err(e) => {
                        respond_json(req, 400, &json!({ "error": format!("Invalid JSON: {e}") }));
                        return;
                    }
                }
            };

            match url_path.as_str() {
                "/tasks/submit" => {
                    let action = body
                        .get("actionId")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let args = body.get("arguments").cloned().unwrap_or_else(|| json!({}));
                    respond_json(req, 200, &mgr_ref.submit(action, args));
                }
                "/tasks/status" => {
                    let tid = body.get("taskId").and_then(Value::as_str).unwrap_or("");
                    respond_json(req, 200, &mgr_ref.status(tid));
                }
                "/tasks/cancel" => {
                    let tid = body.get("taskId").and_then(Value::as_str).unwrap_or("");
                    respond_json(req, 200, &mgr_ref.cancel(tid));
                }
                "/models/unload" => {
                    mgr_ref.unload_models();
                    respond_json(req, 200, &json!({ "ok": true }));
                }
                "/mcp" => handle_mcp_http(req, &mgr_ref, &body),
                _ => respond_json(
                    req,
                    404,
                    &json!({ "error": format!("Unknown endpoint: {url_path}") }),
                ),
            }
        });
    }
}

fn handle_mcp_http(req: tiny_http::Request, mgr: &UnifiedTaskManager, body: &Value) {
    let rpc_id = body.get("id").cloned().filter(|v| !v.is_null());
    let method = body.get("method").and_then(Value::as_str).unwrap_or("");
    let params = body.get("params").cloned().unwrap_or_else(|| json!({}));

    let Some(id_val) = rpc_id else {
        let _ = req.respond(tiny_http::Response::empty(202));
        return;
    };

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": PLUGIN_ID, "version": PLUGIN_VERSION }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": mcp_tools_schema() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let payload = match name {
                "get_task_status" => {
                    mgr.status(args.get("taskId").and_then(Value::as_str).unwrap_or(""))
                }
                "cancel_task" => {
                    mgr.cancel(args.get("taskId").and_then(Value::as_str).unwrap_or(""))
                }
                other => mgr.submit(other.to_string(), args),
            };
            Ok(json!({
                "content": [{ "type": "text", "text": payload.to_string() }],
                "structuredContent": payload,
            }))
        }
        other => Err(format!("Unknown MCP method: {other}")),
    };

    match result {
        Ok(res) => respond_json(
            req,
            200,
            &json!({ "jsonrpc": "2.0", "id": id_val, "result": res }),
        ),
        Err(msg) => respond_json(
            req,
            200,
            &json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "error": { "code": -32601, "message": msg }
            }),
        ),
    }
}

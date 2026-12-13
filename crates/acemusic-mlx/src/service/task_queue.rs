//! Single-GPU async task queue running both `AceMusicEngine` and `HierarchicalRoFormerSeparator` in-process.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use acemusic_mlx::AceMusicEngine;
use serde_json::{json, Value};

use super::task_actions::{run_generate_action, run_split_stems_action, TaskExecError};
use crate::stems::HierarchicalRoFormerSeparator;

struct TaskRecord {
    action_id: String,
    args: Value,
    status: String,
    finished_at: Option<Instant>,
    cancelled: Arc<AtomicBool>,
    result_payload: Option<Value>,
    error: Option<String>,
}

pub struct UnifiedTaskManager {
    models_dir: PathBuf,
    staging_root: PathBuf,
    tasks: Mutex<HashMap<String, Arc<Mutex<TaskRecord>>>>,
    tx: mpsc::Sender<Option<String>>,
    ace_engine: Mutex<Option<AceMusicEngine>>,
    stem_sep: Mutex<HierarchicalRoFormerSeparator>,
    seq: AtomicU64,
}

impl UnifiedTaskManager {
    pub fn new(models_dir: PathBuf, staging_root: PathBuf, idle_ttl_secs: u64) -> Arc<Self> {
        let _ = std::fs::create_dir_all(&staging_root);
        let (tx, rx) = mpsc::channel::<Option<String>>();
        let sep = HierarchicalRoFormerSeparator::new(models_dir.clone());

        let mgr = Arc::new(Self {
            models_dir,
            staging_root,
            tasks: Mutex::new(HashMap::new()),
            tx,
            ace_engine: Mutex::new(None),
            stem_sep: Mutex::new(sep),
            seq: AtomicU64::new(1),
        });

        let worker = Arc::clone(&mgr);
        std::thread::Builder::new()
            .name("oxitone-acemusic-gpu-worker".into())
            .spawn(move || worker.worker_loop(rx, Duration::from_secs(idle_ttl_secs)))
            .expect("failed to spawn GPU worker thread");
        mgr
    }

    pub fn unload_models(&self) {
        if let Ok(mut guard) = self.ace_engine.lock() {
            if let Some(eng) = guard.as_ref() {
                eng.unload_all();
            }
            *guard = None;
        }
        if let Ok(mut sep) = self.stem_sep.lock() {
            sep.unload();
        }
    }

    pub fn submit(&self, action_id: String, args: Value) -> Value {
        let id_num = self.seq.fetch_add(1, Ordering::Relaxed);
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let task_id = format!("ace_{now_ms:x}_{id_num:04x}");

        let rec = Arc::new(Mutex::new(TaskRecord {
            action_id,
            args,
            status: "Queued...".into(),
            finished_at: None,
            cancelled: Arc::new(AtomicBool::new(false)),
            result_payload: None,
            error: None,
        }));

        {
            let mut map = self.tasks.lock().unwrap();
            if map.len() > 64 {
                let expired: Vec<String> = map
                    .iter()
                    .filter_map(|(k, v)| {
                        v.lock()
                            .ok()
                            .filter(|g| g.finished_at.is_some())
                            .map(|_| k.clone())
                    })
                    .take(16)
                    .collect();
                for k in expired {
                    map.remove(&k);
                    let _ = std::fs::remove_dir_all(self.staging_root.join(&k));
                }
            }
            map.insert(task_id.clone(), rec);
        }
        let _ = self.tx.send(Some(task_id.clone()));
        json!({ "taskId": task_id, "status": "Queued..." })
    }

    pub fn status(&self, task_id: &str) -> Value {
        let map = self.tasks.lock().unwrap();
        let Some(rec) = map.get(task_id) else {
            return json!({ "taskId": task_id, "status": "failed", "error": format!("Unknown taskId: {task_id}") });
        };
        let g = rec.lock().unwrap();
        if let Some(payload) = &g.result_payload {
            let mut out = payload.clone();
            if let Some(obj) = out.as_object_mut() {
                obj.insert("taskId".into(), json!(task_id));
                obj.insert("status".into(), json!("completed"));
            }
            return out;
        }
        if let Some(err) = &g.error {
            return json!({ "taskId": task_id, "status": g.status, "error": err });
        }
        json!({ "taskId": task_id, "status": g.status })
    }

    pub fn cancel(&self, task_id: &str) -> Value {
        let map = self.tasks.lock().unwrap();
        let Some(rec) = map.get(task_id) else {
            return json!({ "ok": false, "taskId": task_id });
        };
        let mut g = rec.lock().unwrap();
        g.cancelled.store(true, Ordering::SeqCst);
        if g.finished_at.is_none() {
            g.status = "cancelled".into();
            g.error = Some("Task cancelled by DAW".into());
        }
        json!({ "ok": true, "taskId": task_id, "status": "cancelled" })
    }

    fn worker_loop(&self, rx: mpsc::Receiver<Option<String>>, idle_ttl: Duration) {
        let mut last_active = Instant::now();
        loop {
            match rx.recv_timeout(Duration::from_secs(15)) {
                Ok(Some(task_id)) => {
                    let Some(rec) = self.tasks.lock().unwrap().get(&task_id).cloned() else {
                        continue;
                    };
                    let (action_id, args, cancel_flag) = {
                        let g = rec.lock().unwrap();
                        if g.cancelled.load(Ordering::SeqCst) {
                            continue;
                        }
                        (
                            g.action_id.clone(),
                            g.args.clone(),
                            Arc::clone(&g.cancelled),
                        )
                    };

                    let res = self.dispatch_task(&task_id, &action_id, &args, &rec, &cancel_flag);
                    let mut g = rec.lock().unwrap();
                    match res {
                        Ok(payload) if !g.cancelled.load(Ordering::SeqCst) => {
                            g.status = "completed".into();
                            g.result_payload = Some(payload);
                        }
                        Ok(_) | Err(TaskExecError::Cancelled) => {
                            g.status = "cancelled".into();
                            g.error = Some("Task cancelled by DAW".into());
                        }
                        Err(TaskExecError::Message(msg)) => {
                            g.status = "failed".into();
                            g.error = Some(msg);
                        }
                    }
                    g.finished_at = Some(Instant::now());
                    last_active = Instant::now();
                }
                Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if last_active.elapsed() > idle_ttl {
                        self.unload_models();
                        last_active = Instant::now();
                    }
                }
            }
        }
    }

    fn dispatch_task(
        &self,
        task_id: &str,
        action_id: &str,
        args: &Value,
        rec: &Arc<Mutex<TaskRecord>>,
        cancel_flag: &Arc<AtomicBool>,
    ) -> Result<Value, TaskExecError> {
        let out_dir = self.staging_root.join(task_id);
        std::fs::create_dir_all(&out_dir).map_err(|e| TaskExecError::Message(e.to_string()))?;

        let set_prog = |msg: &str| {
            if let Ok(mut g) = rec.lock() {
                if !g.cancelled.load(Ordering::Relaxed) && g.finished_at.is_none() {
                    g.status = msg.chars().take(240).collect();
                }
            }
        };
        let is_cancelled = || cancel_flag.load(Ordering::Relaxed);

        match action_id {
            "split_stems" => run_split_stems_action(
                &self.models_dir,
                &out_dir,
                args,
                &self.stem_sep,
                &set_prog,
                &is_cancelled,
            ),
            "generate_music" | "retake_music" => run_generate_action(
                &self.models_dir,
                &out_dir,
                args,
                &self.ace_engine,
                &self.stem_sep,
                &set_prog,
                &is_cancelled,
            ),
            other => Err(TaskExecError::Message(format!(
                "Unsupported generator action: {other}"
            ))),
        }
    }
}

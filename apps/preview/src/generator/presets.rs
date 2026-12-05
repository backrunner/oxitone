//! Built-in Suno MCP presets, field defaults, and server registration submission.
use crate::{
    app::preview::Preview,
    document::wire::DocumentOperation,
    generator::wire::{
        GeneratorAction, GeneratorCommand, GeneratorField, McpPollingSpec, McpServerRegistration,
        McpTransportSpec,
    },
};
use serde_json::Value;
use std::collections::BTreeMap;

impl Preview {
    pub fn submit_add_mcp(&mut self) {
        if !self.commit_generator_field() {
            return;
        }
        let ui = &mut self.document.generators;
        let id = ui.mcp_id.trim().to_owned();
        let name = ui.mcp_name.trim().to_owned();
        if id.is_empty() || id.len() > 128 || name.is_empty() || name.len() > 128 {
            ui.error = Some("Generator ID and display name must be 1–128 characters".into());
            return;
        }
        let transport = if ui.mcp_transport == "stdio" {
            let cmd = ui.mcp_command.trim().to_owned();
            if cmd.is_empty() {
                ui.error = Some("Enter a command for stdio MCP".into());
                return;
            }
            let args: Vec<String> = ui.mcp_args.split_whitespace().map(str::to_owned).collect();
            if args.len() > 64 {
                ui.error = Some("At most 64 arguments are supported for stdio MCP".into());
                return;
            }
            McpTransportSpec::Stdio {
                command: cmd,
                args: (!args.is_empty()).then_some(args),
            }
        } else {
            let url = ui.mcp_url.trim().to_owned();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                ui.error = Some("Enter an http:// or https:// MCP endpoint URL".into());
                return;
            }
            let env = ui
                .mcp_token_env
                .trim()
                .trim_start_matches('$')
                .trim()
                .to_owned();
            if !env.is_empty()
                && (env.len() > 128
                    || !env.bytes().enumerate().all(|(i, b)| {
                        b.is_ascii_uppercase() || b == b'_' || (i > 0 && b.is_ascii_digit())
                    }))
            {
                ui.error =
                    Some("Token env must match UPPER_SNAKE_CASE (e.g. SUNO_MCP_TOKEN)".into());
                return;
            }
            McpTransportSpec::Http {
                url,
                bearer_token_env: (!env.is_empty()).then_some(env),
                headers: None,
            }
        };
        let is_suno = id == "oxitone.suno"
            || matches!(&transport, McpTransportSpec::Http { url, .. } if url.contains("suno.com"));
        let server = McpServerRegistration {
            generator_id: id.clone(),
            version: Some("1.0.0".into()),
            display_name: name,
            vendor: Some(if is_suno { "Suno" } else { "Custom MCP" }.into()),
            transport,
            polling: is_suno.then(suno_polling_spec),
            actions: is_suno.then(suno_default_actions),
        };
        let handle = format!("user:{id}");
        self.document_request(DocumentOperation::Generator {
            command: GeneratorCommand::AddMcp { server },
        });
        if self.document.pending.is_some() {
            self.document.generators.add_mcp_pending = Some(handle);
        }
    }

    pub fn submit_generator_run(&mut self) {
        if !self.commit_generator_field() {
            return;
        }
        let Some((handle, action)) = self.active_generator().and_then(|g| {
            self.active_generator_action(g)
                .map(|a| (g.handle.clone(), a.clone()))
        }) else {
            self.document.generators.error = Some("Select or connect a generator first".into());
            return;
        };
        let start_beat = self
            .document
            .generators
            .start_beat
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.);
        let duration_beats = self
            .document
            .generators
            .duration_beats
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.);
        let (Some(start_beat), Some(duration_beats)) = (start_beat, duration_beats) else {
            self.document.generators.error =
                Some("Start beat (>= 0) and length beats (> 0) must be finite numbers".into());
            return;
        };
        let key = format!("{handle}/{}", action.id);
        let mut values: BTreeMap<String, Value> = self
            .document
            .generators
            .field_values
            .get(&key)
            .cloned()
            .unwrap_or_default();
        for field in &action.fields {
            if !values.contains_key(&field.id) {
                if let Some(default) = default_field_value(field) {
                    values.insert(field.id.clone(), default);
                }
            }
        }
        let track = self.effective_target_track();
        let source_clip = (action.kind == "transformAudio")
            .then(|| self.selected_sample_clip_ref())
            .flatten();
        self.document_request(DocumentOperation::Generator {
            command: GeneratorCommand::Run {
                generator: handle,
                action_id: action.id,
                values,
                track,
                start_beat,
                duration_beats,
                reference_audio: action
                    .accepts_reference_audio
                    .filter(|v| *v)
                    .map(|_| self.document.generators.reference_audio),
                source_clip,
            },
        });
    }
}

pub fn default_field_value(field: &GeneratorField) -> Option<Value> {
    if let Some(v) = &field.default_text {
        return Some(Value::String(v.clone()));
    }
    if let Some(v) = field.default_number {
        return Some(Value::from(v));
    }
    if let Some(v) = field.default_toggle {
        return Some(Value::Bool(v));
    }
    if field.kind == "select" {
        if let Some(first) = field.options.as_ref().and_then(|o| o.first()) {
            return Some(Value::String(first.clone()));
        }
    }
    None
}

fn suno_polling_spec() -> McpPollingSpec {
    McpPollingSpec {
        status_tool: "get_task_status".into(),
        task_id_field: Some("taskId".into()),
        status_arg_field: Some("taskId".into()),
        status_field: Some("status".into()),
        completed_values: Some(vec![
            "complete".into(),
            "completed".into(),
            "succeeded".into(),
            "done".into(),
        ]),
        failed_values: Some(vec!["failed".into(), "error".into(), "cancelled".into()]),
        interval_ms: Some(2000),
        max_attempts: Some(180),
    }
}

fn suno_default_actions() -> Vec<GeneratorAction> {
    vec![
        GeneratorAction {
            id: "generate_music".into(),
            title: "Generate Music".into(),
            kind: "generateAudio".into(),
            description: Some("Generate audio takes synced to the Arrangement selection.".into()),
            accepts_selection: Some(true),
            accepts_reference_audio: Some(true),
            fields: vec![
                text_field("prompt", "textarea", "Prompt / Lyrics", true),
                text_field("style", "text", "Style Tags", false),
                GeneratorField {
                    id: "instrumental".into(),
                    kind: "toggle".into(),
                    label: "Instrumental".into(),
                    required: None,
                    default_text: None,
                    default_number: None,
                    default_toggle: Some(false),
                    min: None,
                    max: None,
                    options: None,
                },
            ],
        },
        GeneratorAction {
            id: "extract_stems".into(),
            title: "Split Stems".into(),
            kind: "transformAudio".into(),
            description: Some("Separate clip audio into aligned Arrangement tracks.".into()),
            accepts_selection: Some(false),
            accepts_reference_audio: Some(false),
            fields: vec![GeneratorField {
                id: "mode".into(),
                kind: "select".into(),
                label: "Split Mode".into(),
                required: None,
                default_text: Some("all-stems".into()),
                default_number: None,
                default_toggle: None,
                min: None,
                max: None,
                options: Some(vec!["all-stems".into(), "2-stem".into()]),
            }],
        },
    ]
}

fn text_field(id: &str, kind: &str, label: &str, required: bool) -> GeneratorField {
    GeneratorField {
        id: id.into(),
        kind: kind.into(),
        label: label.into(),
        required: required.then_some(true),
        default_text: None,
        default_number: None,
        default_toggle: None,
        min: None,
        max: None,
        options: None,
    }
}

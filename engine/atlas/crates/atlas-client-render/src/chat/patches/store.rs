use super::{BOUNDARY, ChatSource, Message, PatchMessage, format::player_name};
use crate::{chat::Tag, text::Text};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_LOG_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|err| err.to_string())?;
    let parent = path.parent().ok_or("no parent folder")?;
    fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    let temporary = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        Local::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|err| err.to_string())?;
    let result = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result.map_err(|err| err.to_string())
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Data {
    pub messages: Vec<Value>,
    pub history: Vec<String>,
}
pub(super) struct Log {
    path: PathBuf,
    pub data: Data,
    pub ids: Vec<u64>,
    pub dirty: bool,
    readable: bool,
}
impl Log {
    pub(super) fn new(home: &Path) -> Self {
        Self {
            path: home.join("logs/chatlog.json"),
            data: Data::default(),
            ids: Vec::new(),
            dirty: false,
            readable: true,
        }
    }
    pub(super) fn reload(&mut self, limit: usize) -> Result<(), String> {
        self.readable = false;
        let metadata = match fs::metadata(&self.path) {
            Ok(metadata) => Some(metadata),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => return Err(err.to_string()),
        };
        let mut data: Data = if let Some(metadata) = metadata {
            if metadata.len() > MAX_LOG_BYTES {
                return Err("chat log exceeds the supported size".into());
            }
            let bytes = fs::read(&self.path).map_err(|err| err.to_string())?;
            serde_json::from_slice(&bytes).map_err(|err| err.to_string())?
        } else {
            Data::default()
        };
        trim(&mut data.messages, limit);
        trim(&mut data.history, limit);
        self.data = data;
        self.ids.clear();
        self.dirty = false;
        self.readable = true;
        Ok(())
    }
    pub(super) fn add(
        &mut self,
        message: &Message,
        [timestamp, body, counter]: [Text; 3],
        limit: usize,
    ) {
        let mut timestamp = timestamp.component();
        if !timestamp.is_object() {
            timestamp = json!({"text": timestamp.as_str().unwrap_or_default()});
        }
        timestamp["insertion"] = Value::String(message.patches.when.to_string());
        let mut value =
            json!({"text": "", "extra": [timestamp, body.component(), counter.component()]});
        if let Some(uuid) = message.patches.sender_uuid {
            // Local metadata; vanilla's component parser ignores unknown keys.
            value["atlas_sender_uuid"] = Value::String(uuid.to_string());
        }
        self.data.messages.push(value);
        self.ids.push(message.patches.id);
        trim(&mut self.data.messages, limit);
        trim(&mut self.ids, limit);
        self.dirty = true;
    }
    pub(super) fn remove(&mut self, message: &Message) {
        if let Some(index) = self.ids.iter().position(|&id| id == message.patches.id) {
            self.ids.remove(index);
            self.data.messages.remove(index);
            self.dirty = true;
        }
    }
    pub(super) fn remember(&mut self, input: &str, limit: usize) {
        self.data.history.push(input.to_owned());
        trim(&mut self.data.history, limit);
        self.dirty = true;
    }
    pub(super) fn clear(&mut self, action: &str) {
        if action != "clearHistory" {
            self.data.messages.clear();
            self.ids.clear();
        }
        if action != "clearMessages" {
            self.data.history.clear();
        }
        self.dirty = true;
    }
    pub(super) fn save(&mut self, force: bool) -> Result<(), String> {
        if force || self.dirty {
            if !self.readable {
                return Err("the original chat log could not be read".into());
            }
            write_json(&self.path, &self.data)?;
            self.dirty = false;
        }
        Ok(())
    }
    pub(super) fn backup(&self) -> Result<(), String> {
        let name = format!("backup_{}.json", Local::now().format("%Y-%m-%d_%H.%M.%S"));
        let path = self.path.with_file_name(name);
        if path.exists() {
            return Err("a backup for this timestamp already exists".into());
        }
        write_json(&path, &self.data)
    }
}
pub(super) fn trim<T>(items: &mut Vec<T>, limit: usize) {
    if items.len() > limit {
        items.drain(..items.len() - limit);
    }
}
fn to_text(value: &Value) -> Text {
    crate::component::to_text(value, &mut |_| Text::empty())
}
pub(super) fn restored(value: &Value, id: u64, ticks: u64) -> Message {
    let mut when = 0;
    let mut boundary = false;
    let mut repeats = 1;
    let parts = value
        .get("extra")
        .and_then(Value::as_array)
        .filter(|parts| parts.len() == 3)
        .and_then(|parts| {
            when = parts[0].get("insertion")?.as_str()?.parse().ok()?;
            let result = [to_text(&parts[0]), to_text(&parts[1]), to_text(&parts[2])];
            boundary = result[1].spans.iter().any(|span| {
                span.style
                    .insertion
                    .as_deref()
                    .is_some_and(|s| s.starts_with(BOUNDARY))
            });
            repeats = result[2]
                .plain()
                .chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .unwrap_or(1);
            Some(Box::new(result))
        });
    let body = parts
        .as_ref()
        .map_or_else(|| to_text(value), |parts| parts[1].clone());
    let source = if player_name(&body).is_some() {
        ChatSource::Player
    } else {
        ChatSource::Server
    };
    Message {
        added: ticks,
        time: (0, 0),
        repeats,
        wrapped: 0,
        content: body,
        tag: Some(Arc::new(Tag {
            color: 3682229,
            icon: false,
            text: Text::translate("text.chatpatches.restored", &[]),
        })),
        source,
        signature: None,
        patches: PatchMessage {
            id,
            when,
            restored: true,
            boundary,
            parts,
            sender_uuid: value
                .get("atlas_sender_uuid")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok()),
        },
    }
}

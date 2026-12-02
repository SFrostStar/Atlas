//! Chat Patches 8.0-alpha.8 behavior (OBro1961). Rust implementation.
mod format;
mod store;

use super::{Chat, ChatSource, Message};
use crate::{
    hud::HudAtlas,
    text::{self, Style, Text},
};
use chrono::Local;
use format::{decorate, parts, player_name};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use store::Log;

pub(super) const BOUNDARY: &str = "chatpatches:boundary_line";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatPatchConfig {
    pub time: bool,
    pub time_system_messages: bool,
    pub time_date: String,
    pub time_format: String,
    pub time_color: u32,
    pub hover: bool,
    pub hover_date: String,
    pub hover_format: String,
    pub hover_color: u32,
    pub counter: bool,
    pub counter_format: String,
    pub counter_color: u32,
    pub counter_check_style: bool,
    pub compact_chat: bool,
    pub compact_distance: u32,
    pub boundary: bool,
    pub boundary_format: String,
    pub boundary_color: u32,
    pub chatlog: bool,
    pub chatlog_save_interval: u32,
    pub name: bool,
    pub name_format: String,
    pub name_color: u32,
    pub chat_max_messages: u32,
    pub chat_width: u32,
    pub chat_height: u32,
    pub chat_shift: i32,
    pub dynamic_chat_shift: bool,
    pub vanilla_clearing: bool,
    pub chat_hide_packet: bool,
    pub message_drafting: bool,
    pub only_invasive_drafting: bool,
    pub context_menu: bool,
    pub context_deletion_warning: bool,
    pub context_outline_color: u32,
    pub context_reply_format: String,
    pub search: bool,
    pub search_drafting: bool,
    pub search_prefix: bool,
    pub case_sensitive: bool,
    pub regex: bool,
    pub log_message_structures: bool,
}
impl Default for ChatPatchConfig {
    fn default() -> Self {
        Self {
            time: true,
            time_system_messages: true,
            time_date: "HH:mm:ss".into(),
            time_format: "[$]".into(),
            time_color: text::LIGHT_PURPLE,
            hover: true,
            hover_date: "MM/dd/yyyy".into(),
            hover_format: "$".into(),
            hover_color: text::WHITE,
            counter: true,
            counter_format: "&8(&7x&r$&8)".into(),
            counter_color: text::YELLOW,
            counter_check_style: false,
            compact_chat: false,
            compact_distance: 0,
            boundary: true,
            boundary_format: "&8[&r$&8]".into(),
            boundary_color: text::AQUA,
            chatlog: true,
            chatlog_save_interval: 0,
            name: true,
            name_format: "<$>".into(),
            name_color: text::WHITE,
            chat_max_messages: 16384,
            chat_width: 0,
            chat_height: 0,
            chat_shift: 0,
            dynamic_chat_shift: true,
            vanilla_clearing: false,
            chat_hide_packet: true,
            message_drafting: false,
            only_invasive_drafting: false,
            context_menu: true,
            context_deletion_warning: true,
            context_outline_color: text::AQUA,
            context_reply_format: "/msg $ ".into(),
            search: true,
            search_drafting: true,
            search_prefix: false,
            case_sensitive: true,
            regex: false,
            log_message_structures: false,
        }
    }
}
impl ChatPatchConfig {
    fn path(home: &Path) -> PathBuf {
        home.join("config/chatpatches.json")
    }
    pub fn load(home: &Path) -> Self {
        let path = Self::path(home);
        if fs::metadata(&path).is_ok_and(|metadata| metadata.len() <= 65536)
            && let Ok(bytes) = fs::read(&path)
            && let Ok(config) = serde_json::from_slice::<Self>(&bytes)
        {
            return config;
        }
        Self::default()
    }
    pub fn save(&self, home: &Path) -> Result<(), String> {
        store::write_json(&Self::path(home), self)
    }
    pub fn valid_dates(&self) -> bool {
        let now = Local::now();
        format::date(&self.time_date, now).is_some()
            && format::date(&self.hover_date, now).is_some()
    }
    fn limit(&self) -> usize {
        self.chat_max_messages.clamp(1, 32767) as usize
    }
    fn logging(&self) -> bool {
        self.chatlog && !self.vanilla_clearing
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct PatchMessage {
    pub id: u64,
    pub when: i64,
    pub restored: bool,
    pub boundary: bool,
    pub parts: Option<Box<[Text; 3]>>,
    pub sender_uuid: Option<u128>,
}
#[derive(Clone, Debug)]
pub struct PatchTarget {
    pub id: u64,
    pub when: i64,
    pub count: u32,
    pub timestamp: Text,
    pub content: Text,
    pub counter: Text,
    pub sender: Option<String>,
    pub uuid: Option<String>,
}
impl PatchTarget {
    pub fn full(&self) -> Text {
        self.timestamp
            .clone()
            .append(self.content.clone())
            .append(self.counter.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchSearchStatus {
    Empty,
    Matches,
    NoMatches,
    Invalid(String),
}
enum Query {
    Literal { value: String, exact: bool },
    Pattern(regex::Regex),
}
impl Query {
    fn parse(value: &str, config: &ChatPatchConfig) -> Result<Self, String> {
        if config.regex {
            // Java's Matcher.matches() requires a match of the whole message.
            regex::RegexBuilder::new(&format!(r"\A(?:{value})\z"))
                .case_insensitive(!config.case_sensitive)
                .size_limit(1 << 20)
                .build()
                .map(Self::Pattern)
                .map_err(|error| error.to_string())
        } else {
            let exact = config.case_sensitive;
            Ok(Self::Literal {
                value: if exact {
                    value.to_owned()
                } else {
                    value.to_lowercase()
                },
                exact,
            })
        }
    }
    fn matches(&self, text: &str) -> bool {
        match self {
            Self::Literal { value, exact: true } => text.contains(value),
            Self::Literal {
                value,
                exact: false,
            } => text.to_lowercase().contains(value),
            Self::Pattern(regex) => regex.is_match(text),
        }
    }
}
struct Search {
    source: String,
    query: Option<Query>,
    status: PatchSearchStatus,
}

pub(super) struct Patches {
    pub config: ChatPatchConfig,
    log: Log,
    pub shift: i32,
    search: Option<Search>,
    saved_at: Instant,
}
impl Patches {
    pub(super) fn text(&self, message: &Message) -> Text {
        let [time, body, counter] = parts(&self.config, message);
        time.append(body).append(counter)
    }
    pub(super) fn includes(&self, formatted: &Text) -> bool {
        self.search.as_ref().is_none_or(|search| {
            search.status != PatchSearchStatus::Matches
                || search
                    .query
                    .as_ref()
                    .is_none_or(|query| query.matches(&formatted.plain()))
        })
    }
    pub(super) fn remember(&mut self, input: &str) {
        if self.config.logging() {
            self.log.remember(input, self.config.limit());
        }
    }
    pub(super) fn clear(&mut self) {
        if !self.config.vanilla_clearing {
            self.log.clear("clear");
        }
    }
    fn save(&mut self, force: bool) -> Result<(), String> {
        if self.config.logging() {
            self.saved_at = Instant::now();
            self.log.save(force)?;
        }
        Ok(())
    }
}

impl Chat {
    pub fn patch_config(&self) -> Option<&ChatPatchConfig> {
        self.patches.as_ref().map(|patch| &patch.config)
    }
    pub fn enable_patches(
        &mut self,
        atlas: &HudAtlas,
        home: &Path,
        config: ChatPatchConfig,
        ticks: u64,
    ) {
        let load = self
            .patches
            .as_ref()
            .is_none_or(|patch| !patch.config.logging())
            && config.logging();
        if let Some(patch) = &mut self.patches {
            if patch.config.logging() && !config.logging() {
                let _ = patch.save(false);
            }
            patch.config = config;
            patch.search = None;
        } else {
            self.patches = Some(Box::new(Patches {
                config,
                log: Log::new(home),
                shift: 0,
                search: None,
                saved_at: Instant::now(),
            }));
        }
        if load && let Err(err) = self.restore_patch_log(ticks) {
            log::warn!("Could not read Chat Patches log: {err}");
        }
        self.messages.truncate(self.message_limit());
        self.rescale(atlas);
    }
    pub fn disable_patches(&mut self, atlas: &HudAtlas) {
        if self.patches.is_some() {
            self.save_patch_log();
            self.patches = None;
            self.messages.retain(|message| !message.patches.boundary);
            self.messages.truncate(100);
            self.rescale(atlas);
        }
    }
    pub fn save_patch_log(&mut self) {
        if let Some(patch) = &mut self.patches
            && let Err(err) = patch.save(false)
        {
            log::warn!("Could not save Chat Patches log: {err}");
        }
    }
    pub fn tick_patch_log(&mut self, paused: bool) {
        if let Some(patch) = &self.patches
            && patch.config.logging()
            && patch.log.dirty
        {
            let interval = patch.config.chatlog_save_interval;
            let due = if interval == 0 {
                paused && patch.saved_at.elapsed() >= Duration::from_secs(1)
            } else {
                patch.saved_at.elapsed() >= Duration::from_secs(u64::from(interval) * 60)
            };
            if due {
                self.save_patch_log();
            }
        }
    }
    fn restore_patch_log(&mut self, ticks: u64) -> Result<(), String> {
        let Some(patch) = &mut self.patches else {
            return Ok(());
        };
        let limit = patch.config.limit();
        patch.log.reload(limit)?;
        let mut loaded = Vec::with_capacity(patch.log.data.messages.len());
        for value in &patch.log.data.messages {
            self.patch_sequence += 1;
            patch.log.ids.push(self.patch_sequence);
            loaded.push(store::restored(value, self.patch_sequence, ticks));
        }
        loaded.reverse();
        loaded.append(&mut self.messages);
        loaded.truncate(limit);
        self.messages = loaded;
        for input in &patch.log.data.history {
            if self.recent.last() != Some(input) {
                self.recent.push(input.clone());
            }
        }
        store::trim(&mut self.recent, limit);
        Ok(())
    }
    pub fn start_patch_session(&mut self, atlas: &HudAtlas, name: &str, online: bool, ticks: u64) {
        let Some(patch) = &mut self.patches else {
            self.clear();
            return;
        };
        if patch.config.vanilla_clearing {
            self.clear();
            return;
        }
        self.scroll = 0;
        self.new_since_scroll = false;
        self.deletions.clear();
        patch.search = None;
        for message in &mut self.messages {
            message.patches.restored = true;
            message.signature = None;
        }
        let config = &patch.config;
        if !self.messages.is_empty() && config.boundary && !name.is_empty() {
            if self.messages[0].patches.boundary {
                let previous = self.messages.remove(0);
                patch.log.remove(&previous);
            }
            self.patch_sequence += 1;
            let style = Style {
                insertion: Some(format!(
                    "{BOUNDARY}[level={name},side={}]",
                    if online { "SERVER" } else { "CLIENT" }
                )),
                ..Style::default()
            };
            let message = Message {
                added: ticks,
                time: (0, 0),
                repeats: 1,
                wrapped: 0,
                content: decorate(&config.boundary_format, name, config.boundary_color)
                    .with_style(&style),
                tag: None,
                source: ChatSource::Server,
                signature: None,
                patches: PatchMessage {
                    id: self.patch_sequence,
                    restored: true,
                    boundary: true,
                    ..Default::default()
                },
            };
            if config.logging() {
                patch
                    .log
                    .add(&message, parts(config, &message), config.limit());
            }
            self.messages.insert(0, message);
            self.messages.truncate(config.limit());
        }
        self.rewrap(&atlas.font);
    }
    pub fn patch_shift(&mut self, armor: i32, health: f32, absorption: f32, shows_health: bool) {
        if let Some(patch) = &mut self.patches {
            let config = &patch.config;
            let mut shift = config.chat_shift.clamp(-32767, 32767);
            if config.dynamic_chat_shift && shows_health {
                let armor_rows = if armor <= 0 { 0 } else { (armor + 19) / 20 };
                let health_rows = (health + absorption - 1.0) as i32 / 20;
                let n = health_rows as f32;
                let factor = if health_rows > 7 {
                    0.3
                } else {
                    0.00583333 * n.powi(3) - 0.0722619 * n.powi(2) + 0.154048 * n + 0.918571
                };
                let scale = self.options.scale;
                shift += armor_rows * (10.0 / scale).floor() as i32
                    + health_rows * (10.0 * f64::from(factor) / scale).floor() as i32;
            }
            patch.shift = shift;
        }
    }
    pub fn set_patch_search(&mut self, atlas: &HudAtlas, input: &str) -> PatchSearchStatus {
        let Some(patch) = &self.patches else {
            return PatchSearchStatus::Empty;
        };
        if input.is_empty() {
            if self.patches.as_mut().unwrap().search.take().is_some() {
                self.rescale(atlas);
            }
            return PatchSearchStatus::Empty;
        }
        if let Some(cached) = &patch.search
            && cached.source == input
        {
            return cached.status.clone();
        }
        let (query, status) = match Query::parse(input, &patch.config) {
            Ok(query) => {
                let found = self
                    .messages
                    .iter()
                    .any(|message| query.matches(&patch.text(message).plain()));
                (
                    Some(query),
                    if found {
                        PatchSearchStatus::Matches
                    } else {
                        PatchSearchStatus::NoMatches
                    },
                )
            }
            Err(err) => (None, PatchSearchStatus::Invalid(err)),
        };
        self.patches.as_mut().unwrap().search = Some(Search {
            source: input.into(),
            query,
            status: status.clone(),
        });
        self.rescale(atlas);
        status
    }

    pub fn patch_target(&self, height: i32, x: f64, y: f64) -> Option<PatchTarget> {
        let patch = self.patches.as_ref()?;
        let (line, x) = self.line_at(height, x, y)?;
        if x < 0.0 {
            return None;
        }
        let message = self
            .messages
            .iter()
            .find(|m| m.patches.id == line.patch_id)?;
        let [timestamp, content, counter] = parts(&patch.config, message);
        let sender = if message.source == ChatSource::Player {
            player_name(&message.content).map(|(name, _, _)| name)
        } else {
            None
        };
        let uuid = message.patches.sender_uuid.map(|id| {
            let digits = format!("{id:032x}");
            format!(
                "{}-{}-{}-{}-{}",
                &digits[..8],
                &digits[8..12],
                &digits[12..16],
                &digits[16..20],
                &digits[20..]
            )
        });
        Some(PatchTarget {
            id: message.patches.id,
            when: message.patches.when,
            count: message.repeats,
            timestamp,
            content,
            counter,
            sender,
            uuid,
        })
    }
    pub fn patch_rows(&self, id: u64, height: i32) -> Option<[f32; 4]> {
        let scale = self.options.scale as f32;
        let line_height = self.options.line_height() as f32;
        let bottom = self.chat_bottom(height) as f32;
        let mut rows = self
            .lines
            .iter()
            .skip(self.scroll)
            .take(self.lines_per_page(true))
            .enumerate()
            .filter(|(_, line)| line.patch_id == id)
            .map(|(i, _)| i);
        let first = rows.next()?;
        let last = rows.last().unwrap_or(first);
        Some([
            0.0,
            (bottom - (last + 1) as f32 * line_height) * scale,
            self.width_px() as f32,
            (last - first + 1) as f32 * line_height * scale,
        ])
    }
    pub fn patch_remove_message(&mut self, atlas: &HudAtlas, id: u64) {
        if let Some(index) = self
            .messages
            .iter()
            .position(|message| message.patches.id == id)
        {
            let message = self.messages.remove(index);
            if let Some(patch) = &mut self.patches {
                patch.log.remove(&message);
                patch.search = None;
            }
            self.rewrap(&atlas.font);
        }
    }
    pub fn patch_log_action(
        &mut self,
        atlas: &HudAtlas,
        action: &str,
        ticks: u64,
    ) -> Result<(), String> {
        let patch = self.patches.as_mut().ok_or("Chat Patches is disabled")?;
        match action {
            "clear" | "clearMessages" | "clearHistory" => patch.log.clear(action),
            "load" => {
                self.restore_patch_log(ticks)?;
                self.rescale(atlas);
            }
            "save" => patch.save(true)?,
            "backup" => patch.log.backup()?,
            _ => return Err("unknown chat log action".into()),
        }
        Ok(())
    }

    pub(super) fn message_limit(&self) -> usize {
        self.patch_config().map_or(100, ChatPatchConfig::limit)
    }
    pub(super) fn width_px(&self) -> i32 {
        let width = self.patch_config().map_or(0, |config| config.chat_width);
        if width > 0 {
            width.min(32767) as i32
        } else {
            self.options.width_px()
        }
    }
    pub(super) fn height_px(&self, focused: bool) -> i32 {
        let height = if focused {
            self.patch_config().map_or(0, |config| config.chat_height)
        } else {
            0
        };
        if height > 0 {
            height.min(32767) as i32
        } else {
            self.options.height_px(focused)
        }
    }
    pub(super) fn chat_bottom(&self, height: i32) -> i32 {
        crate::hud_layout::floor((height - 40) as f32 / self.options.scale as f32)
            - self.patches.as_ref().map_or(0, |patch| patch.shift)
    }
    pub(super) fn push_patched(
        &mut self,
        font: &crate::font::Font,
        mut message: Message,
        focused: bool,
    ) {
        let config = self.patch_config().unwrap();
        let count = if !config.counter {
            0
        } else if !config.compact_chat {
            1
        } else if config.compact_distance > 0 {
            config.compact_distance as usize
        } else {
            self.lines_per_page(true)
        };
        let check_style = config.counter_check_style;
        let log_structures = config.log_message_structures;
        let body = parts(config, &message)[1].clone();
        let match_text = body.plain().to_lowercase();
        let mut remaining = count.min(self.messages.len());
        let mut index = 0;
        let mut merged = false;
        while remaining > 0 && index < self.messages.len() {
            let previous = &self.messages[index];
            let previous_body = parts(self.patch_config().unwrap(), previous)[1].clone();
            let equal = !previous.patches.boundary
                && previous_body.plain().to_lowercase() == match_text
                && (!check_style || format::same_style(&previous_body, &body));
            if equal {
                let prior = self.messages.remove(index);
                self.patches.as_mut().unwrap().log.remove(&prior);
                message.repeats = message.repeats.saturating_add(prior.repeats);
                merged = true;
            } else {
                index += 1;
            }
            remaining -= 1;
        }
        let limit = self.message_limit();
        let patch = self.patches.as_mut().unwrap();
        if log_structures {
            log::debug!("Chat Patches message: {}", patch.text(&message).component());
        }
        if patch.config.logging() {
            patch
                .log
                .add(&message, parts(&patch.config, &message), limit);
        }
        let search_changed = if patch
            .search
            .as_ref()
            .is_some_and(|search| search.status == PatchSearchStatus::NoMatches)
        {
            let formatted = patch.text(&message).plain();
            let search = patch.search.as_mut().unwrap();
            if search
                .query
                .as_ref()
                .is_some_and(|query| query.matches(&formatted))
            {
                search.status = PatchSearchStatus::Matches;
                true
            } else {
                false
            }
        } else {
            false
        };
        if merged || search_changed {
            self.messages.insert(0, message);
            self.messages.truncate(limit);
            self.rewrap(font);
        } else {
            message.wrapped = self.add_lines(font, &message, focused);
            self.messages.insert(0, message);
            self.messages.truncate(limit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patched(config: ChatPatchConfig, home: &Path) -> Chat {
        Chat {
            patches: Some(Box::new(Patches {
                config,
                log: Log::new(home),
                shift: 0,
                search: None,
                saved_at: Instant::now(),
            })),
            ..Chat::default()
        }
    }

    #[test]
    fn compaction_checks_the_java_window_and_ignores_case_by_default() {
        let config = ChatPatchConfig {
            compact_chat: true,
            compact_distance: 2,
            chatlog: false,
            ..Default::default()
        };
        let mut chat = patched(config, Path::new("."));
        let font = crate::chat::tests::font();
        for message in ["Repeat", "Different", "REPEAT"] {
            chat.add_message(
                &font,
                Text::literal(message),
                None,
                ChatSource::Server,
                5,
                false,
            );
        }
        assert_eq!(chat.messages.len(), 2);
        assert_eq!(chat.messages[0].repeats, 2);
        assert!(
            chat.message_text(&chat.messages[0])
                .plain()
                .ends_with("REPEAT (x2)")
        );
        assert_eq!(chat.messages[1].content.plain(), "Different");
    }

    #[test]
    fn chat_log_restores_messages_style_timestamp_and_history() {
        let home = std::env::temp_dir().join(format!(
            "atlas-chatpatches-{}-{}",
            std::process::id(),
            Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let config = ChatPatchConfig::default();
        let mut before = patched(config.clone(), &home);
        let font = crate::chat::tests::font();
        before.add_message(
            &font,
            Text::colored("hello", text::AQUA),
            None,
            ChatSource::Server,
            5,
            false,
        );
        before.add_recent("reply");
        let full = before.message_text(&before.messages[0]);
        before.save_patch_log();

        let mut after = patched(config, &home);
        after.restore_patch_log(6).unwrap();
        assert_eq!(after.messages.len(), 1);
        let restored = &after.messages[0];
        assert!(restored.patches.restored);
        assert_eq!(restored.patches.when, before.messages[0].patches.when);
        assert_eq!(after.message_text(restored), full);
        assert_eq!(after.recent, ["reply"]);

        fs::remove_file(home.join("logs/chatlog.json")).unwrap();
        fs::remove_dir(home.join("logs")).unwrap();
        fs::remove_dir(home).unwrap();
    }

    #[test]
    fn regex_mode_requires_the_whole_message_and_uses_the_case_option() {
        let config = ChatPatchConfig {
            regex: true,
            case_sensitive: false,
            ..Default::default()
        };
        let query = Query::parse("world", &config).unwrap();
        assert!(!query.matches("Hello WORLD"));
        assert!(query.matches("WORLD"));
        assert!(
            Query::parse(".*world", &config)
                .unwrap()
                .matches("Hello WORLD")
        );
        assert!(Query::parse("(", &config).is_err());
    }
}

//! Client chat screen for Chat Patches 8.0-alpha.8.
use super::{ChatExit, Game};
use atlas_client::{
    chat::{ChatPatchConfig, PatchSearchStatus, PatchTarget},
    clipboard::{Clipboard, EditShortcut},
    hud::HudBatch,
    screen_draw::{self, Measure, TextField},
    text::{self, ClickEvent, Text},
};
use serde_json::Value;
use winit::keyboard::KeyCode;

const ID: &str = "atlas-chatpatches";
const SEARCH: &str = "text.chatpatches.search.";
const CONTEXT: &str = "text.chatpatches.context.";
const SEARCH_ROW: i32 = 35;

pub(super) struct Ui {
    input: Option<TextField>,
    show_bar: bool,
    settings: bool,
    draft: String,
    status: PatchSearchStatus,
    menu: Option<Menu>,
    delete: Option<(u64, Option<usize>)>,
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            input: None,
            show_bar: true,
            settings: false,
            draft: String::new(),
            status: PatchSearchStatus::Empty,
            menu: None,
            delete: None,
        }
    }
}
struct Menu {
    target: PatchTarget,
    at: (f32, f32),
    columns: [Vec<Entry>; 2],
    focused: usize,
}
struct Entry {
    label: Text,
    action: Action,
}
enum Action {
    Copy(String),
    Reply(String),
    Delete,
}

fn search_box(width: i32, height: i32) -> (i32, i32, i32, i32) {
    (22, height - 31, width / 4, 12)
}
fn tr(prefix: &str, key: &str) -> Text {
    Text::translate(&format!("{prefix}{key}"), &[])
}
fn rect_hit(rect: [f32; 4], cursor: (f32, f32)) -> bool {
    atlas_client::ui::hovered(cursor, rect[0], rect[1], rect[2], rect[3])
}

impl Game<'_> {
    pub(in crate::game) fn chat_patches_config_value(&self) -> Value {
        let config = self
            .ui
            .chat
            .patch_config()
            .cloned()
            .unwrap_or_else(|| ChatPatchConfig::load(&Self::game_dir()));
        serde_json::to_value(config).unwrap_or_default()
    }
    pub(in crate::game) fn chat_patches_config_default() -> Value {
        serde_json::to_value(ChatPatchConfig::default()).unwrap_or_default()
    }
    pub(in crate::game) fn chat_patches_apply(&mut self, value: Value) -> Result<(), String> {
        let config =
            serde_json::from_value::<ChatPatchConfig>(value).map_err(|err| err.to_string())?;
        if !config.valid_dates() {
            return Err(atlas_client::lang::get("atlas.ports.invalid_config"));
        }
        config.save(&Self::game_dir())?;
        if self.atlas_port_on(ID) {
            self.set_chat_patches(config);
        }
        Ok(())
    }
    pub(in crate::game) fn chat_patches_config_action(
        &mut self,
        action: &str,
        draft: &mut Value,
    ) -> Result<(), String> {
        let home = Self::game_dir();
        match action {
            "reloadConfig" => {
                let config = ChatPatchConfig::load(&home);
                *draft = serde_json::to_value(&config).map_err(|err| err.to_string())?;
                self.set_chat_patches(config);
            }
            "openFolder" => {
                let folder = home.join("logs");
                std::fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
                super::super::packs::open_folder(&folder);
            }
            _ => {
                self.sync_chat_patches();
                let ticks = self.visual_ticks();
                self.ui
                    .chat
                    .patch_log_action(&self.gui.atlas, action, ticks)?;
            }
        }
        Ok(())
    }
    pub(in crate::game) fn sync_chat_patches(&mut self) {
        let enabled = self.options.execution_role.is_client() && self.atlas_port_on(ID);
        if enabled && self.ui.chat.patch_config().is_none() {
            self.set_chat_patches(ChatPatchConfig::load(&Self::game_dir()));
        } else if !enabled && self.ui.chat.patch_config().is_some() {
            self.ui.chat.disable_patches(&self.gui.atlas);
            self.ui.chat_patches = Ui::default();
        }
    }
    fn set_chat_patches(&mut self, mut config: ChatPatchConfig) {
        // Split players have separate onscreen histories but share one game directory.
        if self.options.split_guest {
            config.chatlog = false;
        }
        let ticks = self.visual_ticks();
        self.ui
            .chat
            .enable_patches(&self.gui.atlas, &Self::game_dir(), config, ticks);
    }
    pub(in crate::game) fn chat_patches_session(&mut self, name: &str, online: bool) {
        self.sync_chat_patches();
        let ticks = self.visual_ticks();
        self.ui
            .chat
            .start_patch_session(&self.gui.atlas, name, online, ticks);
    }
    pub(super) fn chat_patches_draft(&self, exit: ChatExit, text: &str) -> Option<bool> {
        let config = self.ui.chat.patch_config()?;
        Some(
            text != "/"
                && exit != ChatExit::Done
                && (config.message_drafting
                    || config.only_invasive_drafting && exit == ChatExit::Interrupted),
        )
    }
    pub(super) fn chat_patches_open(&mut self, width: i32, height: i32) {
        let Some(config) = self.ui.chat.patch_config() else {
            return;
        };
        if !config.search {
            return;
        }
        let (x, y, w, h) = search_box(width, height);
        let mut field = TextField::new(x, y, w, h);
        field.max_length = 256;
        field.bordered = false;
        field.hint = Some(tr(SEARCH, "suggestion"));
        field.message = tr(SEARCH, "suggestion").plain();
        let ui = &mut self.ui.chat_patches;
        if config.search_drafting {
            field.set_value(&Measure(&self.gui.atlas.font), &ui.draft);
        }
        ui.input = Some(field);
    }
    pub(super) fn chat_patches_close(&mut self) {
        let ui = &mut self.ui.chat_patches;
        if let Some(field) = ui.input.take() {
            ui.draft = field.value;
        }
        ui.settings = false;
        ui.menu = None;
        ui.delete = None;
        ui.status = PatchSearchStatus::Empty;
        self.ui.chat.set_patch_search(&self.gui.atlas, "");
    }
    pub(super) fn chat_patches_update(&mut self, focused: bool) {
        self.sync_chat_patches();
        if self.ui.chat.patch_config().is_none() {
            return;
        }
        if let Some(player) = self.player.as_mut() {
            let armor = player
                .attribute("minecraft:armor")
                .or_else(|_| player.attribute("armor"))
                .unwrap_or(0.0) as i32;
            let shows_health = matches!(
                self.mode,
                atlas_client::command::args::GameMode::Survival
                    | atlas_client::command::args::GameMode::Adventure
            );
            self.ui.chat.patch_shift(
                armor,
                player.health.health(),
                player.health.absorption(),
                shows_health,
            );
        }
        self.ui.chat.tick_patch_log(self.pause);
        let input = self
            .ui
            .chat_patches
            .input
            .as_ref()
            .filter(|_| focused)
            .map_or("", |field| field.value.as_str());
        self.ui.chat_patches.status = self.ui.chat.set_patch_search(&self.gui.atlas, input);
    }
    pub(super) fn chat_patches_type(&mut self, text: &str) -> bool {
        if let Some(input) = self
            .ui
            .chat_patches
            .input
            .as_mut()
            .filter(|input| input.focused)
        {
            input.insert_text(&Measure(&self.gui.atlas.font), text);
            return true;
        }
        false
    }
    pub(super) fn chat_patches_shortcut(&mut self, shortcut: EditShortcut) -> bool {
        if self.ui.chat_patches.menu.is_some() || self.ui.chat_patches.delete.is_some() {
            return true;
        }
        if let Some(input) = self
            .ui
            .chat_patches
            .input
            .as_mut()
            .filter(|input| input.focused)
        {
            input.shortcut(
                &Measure(&self.gui.atlas.font),
                shortcut,
                &mut self.clipboard,
            );
            return true;
        }
        false
    }
    fn chat_patches_unfocus_search(&mut self) {
        if let Some(input) = &mut self.ui.chat_patches.input {
            input.focused = false;
        }
        if let Some(screen) = &mut self.ui.chat_screen {
            screen.input.focused = true;
        }
    }
}

fn copy_entry(key: &str, value: impl Into<String>) -> Entry {
    Entry {
        label: tr(CONTEXT, key),
        action: Action::Copy(value.into()),
    }
}
fn text_codes(text: &Text) -> String {
    let mut out = String::new();
    let mut color = None;
    for span in &text.spans {
        if color != span.style.color
            || [
                span.style.bold,
                span.style.italic,
                span.style.underlined,
                span.style.strikethrough,
                span.style.obfuscated,
            ]
            .into_iter()
            .any(|v| v.is_some())
        {
            out.push_str("&r");
            color = span.style.color;
            if let Some(value) = color {
                if let Some((code, _, _)) = text::COLORS.iter().find(|(_, _, rgb)| *rgb == value) {
                    out.push('&');
                    out.push(*code);
                } else {
                    out.push_str(&format!("&#{value:06x}"));
                }
            }
            for (enabled, code) in [
                (span.style.obfuscated, 'k'),
                (span.style.bold, 'l'),
                (span.style.strikethrough, 'm'),
                (span.style.underlined, 'n'),
                (span.style.italic, 'o'),
            ] {
                if enabled == Some(true) {
                    out.push('&');
                    out.push(code);
                }
            }
        }
        out.push_str(&span.text);
    }
    out
}
impl Menu {
    fn new(target: PatchTarget, at: (f32, f32), config: &ChatPatchConfig) -> Self {
        let full = target.full();
        let raw = full.plain();
        let mut main = vec![copy_entry("copyText", &raw)];
        let mut actions = vec![
            copy_entry("rawText", &raw),
            copy_entry("formattedString", text_codes(&full)),
        ];
        if !target.timestamp.is_empty() {
            actions.push(copy_entry(
                "noTimestampText",
                target
                    .content
                    .clone()
                    .append(target.counter.clone())
                    .plain(),
            ));
        }
        if !target.counter.is_empty() {
            actions.push(copy_entry(
                "noCounterText",
                target
                    .timestamp
                    .clone()
                    .append(target.content.clone())
                    .plain(),
            ));
        }
        actions.push(copy_entry("jsonString", full.component().to_string()));
        if !target.timestamp.is_empty() {
            main.push(copy_entry("timestamp", target.timestamp.plain()));
            actions.push(copy_entry("timestampText", target.timestamp.plain()));
            if let Some(hover) = target
                .timestamp
                .spans
                .iter()
                .find_map(|span| span.style.hover.as_deref())
            {
                actions.push(copy_entry("timestampHoverText", hover.plain()));
            }
        }
        if !target.counter.is_empty() {
            main.push(copy_entry("counter", target.counter.plain()));
            actions.push(copy_entry("counterText", target.counter.plain()));
            actions.push(copy_entry("counterValue", target.count.to_string()));
        }
        if target.when != 0 {
            main.push(copy_entry("unix", target.when.to_string()));
        }
        let mut links = Vec::new();
        for span in &full.spans {
            if let Some(ClickEvent::OpenFile(path) | ClickEvent::OpenUrl(path)) = &span.style.click
                && !links.contains(path)
            {
                links.push(path.clone());
            }
        }
        for word in raw.split_whitespace() {
            let word = word.trim_matches(['(', ')', '[', ']', ',', '.', '"', '<', '>', ';']);
            if (word.starts_with("https://")
                || word.starts_with("http://")
                || word.starts_with("www."))
                && !links.iter().any(|url| url == word)
            {
                links.push(word.to_owned());
            }
        }
        if let Some(first) = links.first() {
            main.push(copy_entry("links", first));
        }
        for (index, link) in links.into_iter().enumerate() {
            actions.push(Entry {
                label: Text::tr("text.chatpatches.context.linkN", &[&(index + 1)]),
                action: Action::Copy(link),
            });
        }
        if let Some(sender) = &target.sender {
            main.push(copy_entry("sender", sender));
            actions.push(copy_entry("name", sender));
            if let Some(uuid) = &target.uuid {
                actions.push(copy_entry("uuid", uuid));
            }
            main.push(Entry {
                label: tr(CONTEXT, "reply"),
                action: Action::Reply(config.context_reply_format.replace('$', sender)),
            });
        }
        main.push(Entry {
            label: tr(CONTEXT, "delete"),
            action: Action::Delete,
        });
        Self {
            target,
            at,
            columns: [main, actions],
            focused: 0,
        }
    }
    fn layout(
        &self,
        atlas: &atlas_client::hud::HudAtlas,
        size: (f32, f32),
    ) -> Vec<(usize, &Entry, [f32; 4])> {
        let width = self.columns.each_ref().map(|column| {
            column
                .iter()
                .map(|entry| atlas.font.width_text(&entry.label) + 8.0)
                .fold(50.0, f32::max)
        });
        let height = self.columns.iter().map(Vec::len).max().unwrap_or(0) as f32 * 14.0;
        let x = self
            .at
            .0
            .min(size.0 - width.iter().sum::<f32>() - 4.0)
            .max(0.0);
        let y = self.at.1.min(size.1 - height - 4.0).max(0.0);
        let mut entries = Vec::new();
        for (index, column) in self.columns.iter().enumerate() {
            let x = x + if index == 0 { 0.0 } else { width[0] + 4.0 };
            for (row, entry) in column.iter().enumerate() {
                entries.push((
                    entries.len(),
                    entry,
                    [x, y + row as f32 * 14.0, width[index], 14.0],
                ));
            }
        }
        entries
    }
    fn length(&self) -> usize {
        self.columns.iter().map(Vec::len).sum()
    }
    fn entry(&self, index: usize) -> Option<&Entry> {
        self.columns.iter().flatten().nth(index)
    }
}

impl Game<'_> {
    fn patch_viewport(&self) -> (f32, f32) {
        let b = HudBatch::new(
            self.renderer
                .as_ref()
                .map_or([1280, 720], |r| [r.config.width, r.config.height]),
        );
        (b.width, b.height)
    }
    fn patch_delete_confirm(
        &self,
        size: (f32, f32),
        focus: Option<usize>,
    ) -> crate::confirm_screen::Confirm {
        let mut dialog = crate::confirm_screen::Confirm::new(
            &self.gui.atlas.font,
            size,
            &tr(CONTEXT, "delete"),
            &tr(CONTEXT, "delete.confirm"),
        );
        dialog.focus = focus;
        dialog.declare_no();
        dialog
    }
    fn patch_finish_delete(&mut self, confirm: bool) {
        if let Some((id, _)) = self.ui.chat_patches.delete.take()
            && confirm
        {
            self.ui.chat.patch_remove_message(&self.gui.atlas, id);
        }
    }
    fn patch_menu_action(&mut self, index: usize) {
        let Some(menu) = self.ui.chat_patches.menu.take() else {
            return;
        };
        let Some(entry) = menu.entry(index) else {
            return;
        };
        match &entry.action {
            Action::Copy(value) => {
                self.clipboard.set(value);
                self.titles
                    .set_overlay(tr(CONTEXT, "copied").with_color(text::GREEN), false);
            }
            Action::Reply(input) => {
                let _ = self.native_set_chat_input(input, input.chars().count());
                self.chat_patches_unfocus_search();
            }
            Action::Delete => {
                if self
                    .ui
                    .chat
                    .patch_config()
                    .is_some_and(|config| config.context_deletion_warning)
                {
                    self.ui.chat_patches.delete = Some((menu.target.id, None));
                } else {
                    self.ui
                        .chat
                        .patch_remove_message(&self.gui.atlas, menu.target.id);
                }
            }
        }
    }
    pub(super) fn chat_patches_key(
        &mut self,
        key: KeyCode,
        typed: Option<&str>,
        shift: bool,
        ctrl: bool,
    ) -> bool {
        if let Some((_, focus)) = self.ui.chat_patches.delete {
            match key {
                KeyCode::Escape => self.patch_finish_delete(false),
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                    if let Some(focus) = focus {
                        self.patch_finish_delete(focus == 0);
                    }
                }
                KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Tab => {
                    let focus = if key == KeyCode::Tab {
                        focus.map_or(usize::from(shift), |i| 1 - i)
                    } else {
                        usize::from(key == KeyCode::ArrowRight)
                    };
                    if let Some((_, selection)) = &mut self.ui.chat_patches.delete {
                        *selection = Some(focus);
                    }
                }
                _ => {}
            }
            return true;
        }
        if let Some(menu) = &mut self.ui.chat_patches.menu {
            match key {
                KeyCode::Escape => self.ui.chat_patches.menu = None,
                KeyCode::ArrowUp | KeyCode::ArrowLeft => {
                    menu.focused = (menu.focused + menu.length() - 1) % menu.length()
                }
                KeyCode::ArrowDown | KeyCode::ArrowRight | KeyCode::Tab => {
                    menu.focused = if key == KeyCode::Tab && shift {
                        (menu.focused + menu.length() - 1) % menu.length()
                    } else {
                        (menu.focused + 1) % menu.length()
                    };
                }
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                    let index = menu.focused;
                    self.patch_menu_action(index);
                }
                _ => {}
            }
            return true;
        }
        if matches!(key, KeyCode::Escape | KeyCode::PageUp | KeyCode::PageDown) {
            return false;
        }
        if let Some(field) = self
            .ui
            .chat_patches
            .input
            .as_mut()
            .filter(|field| field.focused)
        {
            let measure = Measure(&self.gui.atlas.font);
            if field.key(&measure, key, shift, ctrl).is_none() {
                if key == KeyCode::Tab {
                    self.chat_patches_unfocus_search();
                } else if let Some(text) = typed {
                    field.insert_text(&measure, text);
                }
            }
            return true;
        }
        false
    }
}

fn search_toggle_label(key: &str, enabled: bool) -> Text {
    let state = Text::translate(if enabled { "options.on" } else { "options.off" }, &[]);
    Text::option_name_value(tr(SEARCH, key), state)
}

impl Game<'_> {
    pub(in crate::game) fn chat_patches_right_click(&mut self) {
        self.chat_patches_click(true);
    }
    pub(super) fn chat_patches_click(&mut self, right: bool) -> bool {
        let Some(config) = self.ui.chat.patch_config() else {
            return false;
        };
        let size = self.patch_viewport();
        let cursor = self.cursor;
        let h = size.1 as i32;
        if let Some((_, focus)) = self.ui.chat_patches.delete {
            if !right && let Some(answer) = self.patch_delete_confirm(size, focus).answer_at(cursor)
            {
                self.patch_finish_delete(answer);
            }
            return true;
        }
        if config.search && rect_hit([2.0, (h - SEARCH_ROW) as f32, 16.0, 16.0], cursor) {
            if right {
                self.ui.chat_patches.settings = !self.ui.chat_patches.settings;
            } else {
                self.ui.chat_patches.show_bar = !self.ui.chat_patches.show_bar;
                self.chat_patches_unfocus_search();
            }
            self.ui.chat_patches.menu = None;
            return true;
        }
        if config.search
            && self.ui.chat_patches.settings
            && rect_hit([2.0, (h - 113) as f32, 146.0, 76.0], cursor)
        {
            if !right {
                for (i, (key, enabled)) in [
                    ("caseSensitive", config.case_sensitive),
                    ("regex", config.regex),
                ]
                .into_iter()
                .enumerate()
                {
                    let label = search_toggle_label(key, enabled);
                    let width = self.gui.atlas.font.width_text(&label) + 10.0;
                    if rect_hit([8.0, (h - 107 + i as i32 * 22) as f32, width, 20.0], cursor) {
                        let mut changed = config.clone();
                        if i == 0 {
                            changed.case_sensitive = !enabled;
                        } else {
                            changed.regex = !enabled;
                        }
                        if let Err(error) = changed.save(&Self::game_dir()) {
                            log::warn!("Could not save chat search settings: {error}");
                        } else {
                            self.set_chat_patches(changed);
                        }
                        break;
                    }
                }
            }
            return true;
        }
        if !right
            && self.ui.chat_patches.show_bar
            && let Some(field) = &mut self.ui.chat_patches.input
            && rect_hit(
                [
                    field.x as f32,
                    field.y as f32,
                    field.width as f32,
                    field.height as f32,
                ],
                cursor,
            )
        {
            field.focused = true;
            field.click(&Measure(&self.gui.atlas.font), f64::from(cursor.0), false);
            if let Some(screen) = &mut self.ui.chat_screen {
                screen.input.focused = false;
            }
            self.ui.chat_patches.menu = None;
            return true;
        }
        if !right {
            let hit = self.ui.chat_patches.menu.as_ref().and_then(|menu| {
                menu.layout(&self.gui.atlas, size)
                    .into_iter()
                    .find(|(_, _, rect)| rect_hit(*rect, cursor))
                    .map(|(index, _, _)| index)
            });
            if let Some(index) = hit {
                self.patch_menu_action(index);
                return true;
            }
            self.ui.chat_patches.menu = None;
            self.chat_patches_unfocus_search();
            return false;
        }
        if config.context_menu {
            self.ui.chat_patches.menu = self
                .ui
                .chat
                .patch_target(h, f64::from(cursor.0), f64::from(cursor.1))
                .map(|target| Menu::new(target, cursor, config));
            return self.ui.chat_patches.menu.is_some();
        }
        false
    }
    pub(super) fn draw_chat_patches(
        &mut self,
        batch: &mut HudBatch,
        blink: u64,
        background: i32,
    ) -> bool {
        let Some(config) = self.ui.chat.patch_config() else {
            return false;
        };
        let atlas = &self.gui.atlas;
        let measure = Measure(&atlas.font);
        let size = (batch.width, batch.height);
        let h = batch.height as i32;
        let mouse = (self.cursor.0 as i32, self.cursor.1 as i32);
        let state = &mut self.ui.chat_patches;
        let mut draws = Vec::new();
        if config.search {
            let button_y = h - SEARCH_ROW;
            let over_button = screen_draw::inside(mouse, 2, button_y, 16, 16);
            screen_draw::sprite(
                &mut draws,
                if over_button {
                    "atlas/chatpatches/search_focused"
                } else {
                    "atlas/chatpatches/search_unfocused"
                },
                2,
                button_y,
                16,
                16,
            );
            atlas_client::widgets::record_as(
                &tr(SEARCH, "suggestion").plain(),
                [2.0, button_y as f32, 16.0, 16.0],
                true,
                atlas_client::widgets::Kind::Button,
            );
            if state.show_bar
                && let Some(field) = &mut state.input
            {
                let (x, y, w, height) = search_box(batch.width as i32, h);
                (field.x, field.y, field.width, field.height) = (x, y, w, height);
                field.hint = field.value.is_empty().then(|| tr(SEARCH, "suggestion"));
                field.text_color = (0xff000000
                    | match state.status {
                        PatchSearchStatus::Empty => 0xe0e0e0,
                        PatchSearchStatus::Matches => text::GREEN,
                        PatchSearchStatus::NoMatches => text::YELLOW,
                        PatchSearchStatus::Invalid(_) => text::RED,
                    }) as i32;
                screen_draw::fill(
                    &mut draws,
                    20,
                    y - 2,
                    (batch.width * 0.31) as i32,
                    y + height - 2,
                    background,
                );
                field.draw(&mut draws, &measure, blink, None);
                if let PatchSearchStatus::Invalid(error) = &state.status {
                    let first = error
                        .lines()
                        .find(|line| line.starts_with("error:"))
                        .or_else(|| error.lines().next())
                        .unwrap_or(error);
                    screen_draw::text(
                        &mut draws,
                        Text::literal(first),
                        x + w + 8,
                        y,
                        (0xff000000 | text::RED) as i32,
                        true,
                    );
                }
            }
            if state.settings {
                screen_draw::sprite(
                    &mut draws,
                    "atlas/chatpatches/search_panel",
                    2,
                    h - 113,
                    146,
                    76,
                );
                for (i, (key, enabled)) in [
                    ("caseSensitive", config.case_sensitive),
                    ("regex", config.regex),
                ]
                .into_iter()
                .enumerate()
                {
                    let label = search_toggle_label(key, enabled);
                    let w = atlas.font.width_text(&label).ceil() as i32 + 10;
                    let y = h - 107 + i as i32 * 22;
                    screen_draw::button(
                        &mut draws,
                        &measure,
                        &label,
                        8,
                        y,
                        w,
                        20,
                        true,
                        screen_draw::inside(mouse, 8, y, w, 20),
                        blink as i64,
                    );
                }
            }
        }
        screen_draw::paint(batch, atlas, &draws);
        if let Some(menu) = &state.menu {
            if let Some([x, y, w, h]) = self.ui.chat.patch_rows(menu.target.id, batch.height as i32)
            {
                let color =
                    atlas_client::hud_layout::abgr(0xff000000 | config.context_outline_color);
                for [x, y, w, h] in [
                    [x, y, w, 1.0],
                    [x, y + h, w, 1.0],
                    [x, y, 1.0, h],
                    [x + w - 1.0, y, 1.0, h],
                ] {
                    batch.fill(atlas, x, y, w, h, color);
                }
            }
            for (i, entry, rect) in menu.layout(atlas, size) {
                atlas_client::ui::button(
                    batch,
                    atlas,
                    rect[0],
                    rect[1],
                    rect[2],
                    rect[3],
                    &entry.label,
                    true,
                    rect_hit(rect, self.cursor) || i == menu.focused,
                );
            }
            return true;
        }
        if let Some((_, focus)) = state.delete {
            atlas_client::widgets::cover_frame();
            let dialog = self.patch_delete_confirm(size, focus);
            batch.fill(atlas, 0.0, 0.0, batch.width, batch.height, 0xaa000000);
            dialog.draw(
                batch,
                atlas,
                self.cursor,
                [
                    &Text::translate("gui.yes", &[]),
                    &Text::translate("gui.no", &[]),
                ],
            );
            return true;
        }
        state.settings && rect_hit([2.0, (h - 113) as f32, 146.0, 76.0], self.cursor)
    }
}

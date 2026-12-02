//! Item Scroller's three MaLiLib configuration tabs and controls.
use super::{
    Game, ID,
    config::{Config, DefaultValue, OptionSpec, SORT_METHODS, Tab},
    key_name, label, mouse_name,
};
use atlas_client::{
    clipboard::{EditShortcut, Editable},
    hud::{HudAtlas, HudBatch, rgba},
    lang,
    text::Text,
    ui::{self, EditBox},
};
use serde_json::{Value, json};
use winit::{event::MouseButton, keyboard::KeyCode};

type Rect = [f32; 4];
const ROW_Y: f32 = 55.0;
const ROW_H: f32 = 22.0;

#[derive(Default)]
pub(super) struct State {
    tab: Tab,
    top: usize,
    edit: Option<Edit>,
    capture: Option<OptionSpec>,
    chord: Vec<String>,
    settings: Option<OptionSpec>,
}

struct Edit {
    spec: OptionSpec,
    field: EditBox,
}

fn hits(mouse: (f32, f32), [x, y, w, h]: Rect) -> bool {
    ui::hovered(mouse, x, y, w, h)
}

fn row_count(height: f32) -> usize {
    (((height - ROW_Y - 5.0) / ROW_H) as usize).max(1)
}

fn tab_buttons(atlas: &HudAtlas) -> Vec<(Tab, Rect, String)> {
    let mut x = 10.0;
    Tab::ALL
        .into_iter()
        .map(|tab| {
            let text = label(&format!("gui.button.config_gui.{}", tab.label()));
            let width = HudBatch::text_width(atlas, &text) + 10.0;
            let rect = [x, 26.0, width, 20.0];
            x += width + 2.0;
            (tab, rect, text)
        })
        .collect()
}

fn reset_button(atlas: &HudAtlas, width: f32, y: f32) -> Rect {
    let w = HudBatch::text_width(atlas, &lang::get("controls.reset")) + 10.0;
    [width - w - 17.0, y, w, 20.0]
}

fn value_rect(atlas: &HudAtlas, width: f32, y: f32, tab: Tab) -> Rect {
    let x = reset_button(atlas, width, y)[0];
    let w = (if tab == Tab::Hotkeys {
        126.0_f32
    } else {
        100.0
    })
    .min((x - 10.0).max(27.0));
    [x - w - 2.0, y, w, 20.0]
}

fn option_label(tab: Tab, ty: &str, name: &str) -> String {
    let path = format!(
        "itemscroller.config.{}.{ty}.{}",
        tab.label(),
        name.replace('.', "_")
    );
    lang::get_or(&path, name)
}

fn value_label(spec: OptionSpec, value: &Value) -> Text {
    match spec.1 {
        DefaultValue::Bool(_) => Text::tr(
            if value.as_bool() == Some(true) {
                "options.on"
            } else {
                "options.off"
            },
            &[],
        ),
        DefaultValue::Number(..) => Text::literal(value.to_string()),
        DefaultValue::List(_) => Text::tr("selectWorld.edit", &[]),
        DefaultValue::Sort => Text::literal(label(&format!(
            "gui.label.sorting_method.{}",
            value.as_str().unwrap_or(SORT_METHODS[0])
        ))),
        DefaultValue::Binding(_, _) => {
            let keys = value["keys"].as_str().unwrap_or_default();
            if keys.is_empty() {
                Text::tr("key.keyboard.unknown", &[])
            } else {
                Text::literal(keys.replace(',', " + "))
            }
        }
    }
}

fn button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: Rect,
    text: &Text,
    active: bool,
    mouse: (f32, f32),
) {
    let [x, y, w, h] = rect;
    ui::button(batch, atlas, x, y, w, h, text, active, hits(mouse, rect));
}

const BIND_SETTINGS: &[&str] = &[
    "context",
    "activate_on",
    "allow_extra_keys",
    "order_sensitive",
    "exclusive",
    "cancel",
    "allow_empty",
];

fn setting_label(id: &str) -> String {
    lang::get_or(&format!("itemscroller.gui.key_setting.{id}"), id)
}

fn settings_rect(width: f32, height: f32) -> Rect {
    let w = width.min(260.0) - 10.0;
    [(width - w) / 2.0, (height - 182.0).max(0.0) / 2.0, w, 182.0]
}

impl Game<'_> {
    pub(in crate::game) fn atlas_item_scroller_open(&mut self) -> bool {
        if !self.atlas_open_port_screen(ID) {
            return false;
        }
        let state = &mut self.atlas_ports.item_scroller;
        state.config = Config::load(&Self::game_dir());
        state.ui.top = 0;
        state.ui.edit = None;
        state.ui.capture = None;
        state.ui.settings = None;
        state.ui.chord.clear();
        true
    }

    pub(super) fn item_scroller_render_config(&mut self, batch: &mut HudBatch) {
        let atlas = &self.gui.atlas;
        let mouse = self.cursor;
        let width = batch.width;
        let height = batch.height;
        let state = &mut self.atlas_ports.item_scroller;
        let screen = &mut state.ui;
        batch.fill_gradient(
            atlas,
            (0.0, 0.0, width, height),
            rgba(16, 16, 16, 192),
            rgba(16, 16, 16, 222),
        );
        let title = label("gui.title.configs").replacen("%s", "0.26.5", 1);
        batch.text(atlas, &title, 10.0, 10.0, u32::MAX, true);
        for (tab, rect, text) in tab_buttons(atlas) {
            button(
                batch,
                atlas,
                rect,
                &Text::literal(text),
                tab != screen.tab,
                mouse,
            );
        }
        let rows = screen.tab.options();
        screen.top = screen.top.min(rows.len().saturating_sub(row_count(height)));
        let mut tooltip = None;
        for (n, &spec) in rows
            .iter()
            .skip(screen.top)
            .take(row_count(height))
            .enumerate()
        {
            let y = ROW_Y + n as f32 * ROW_H;
            let rect = value_rect(atlas, width, y, screen.tab);
            let value = state.config.get(screen.tab, spec.0);
            let name = option_label(screen.tab, "name", spec.0);
            let from = batch.vertices.len();
            batch.text(atlas, &name, 10.0, y + 6.0, u32::MAX, true);
            batch.clip_since(from, 10.0, y, rect[0] - 3.0, y + ROW_H);
            if hits(mouse, [10.0, y, (rect[0] - 10.0).max(0.0), 20.0]) {
                tooltip = Some(
                    option_label(screen.tab, "comment", spec.0)
                        .split('\n')
                        .map(Text::literal)
                        .collect::<Vec<_>>(),
                );
            }
            if let Some(edit) = screen.edit.as_mut().filter(|e| e.spec.0 == spec.0) {
                [
                    edit.field.x,
                    edit.field.y,
                    edit.field.width,
                    edit.field.height,
                ] = rect;
                edit.field.draw(batch, atlas, None);
            } else {
                let mut value_rect = rect;
                if screen.tab == Tab::Hotkeys {
                    value_rect[2] -= 14.0;
                }
                let value_text = if screen.capture.is_some_and(|e| e.0 == spec.0) {
                    Text::literal(if screen.chord.is_empty() {
                        "…".into()
                    } else {
                        screen.chord.join(" + ")
                    })
                } else {
                    value_label(spec, value)
                };
                button(batch, atlas, value_rect, &value_text, true, mouse);
                if screen.tab == Tab::Hotkeys {
                    let gear = [rect[0] + rect[2] - 13.0, y, 13.0, 20.0];
                    button(batch, atlas, gear, &Text::literal("⚙"), true, mouse);
                }
            }
            button(
                batch,
                atlas,
                reset_button(atlas, width, y),
                &Text::tr("controls.reset", &[]),
                *value != spec.default_value(),
                mouse,
            );
        }
        if rows.len() > row_count(height) {
            let list_h = (height - ROW_Y - 5.0).max(1.0);
            let thumb_h = (list_h * row_count(height) as f32 / rows.len() as f32).max(10.0);
            let thumb_y = ROW_Y
                + (list_h - thumb_h) * screen.top as f32
                    / rows.len().saturating_sub(row_count(height)).max(1) as f32;
            batch.fill(atlas, width - 12.0, ROW_Y, 6.0, list_h, rgba(0, 0, 0, 255));
            batch.fill(
                atlas,
                width - 12.0,
                thumb_y,
                6.0,
                thumb_h,
                rgba(128, 128, 128, 255),
            );
            batch.fill(
                atlas,
                width - 12.0,
                thumb_y,
                5.0,
                (thumb_h - 1.0).max(1.0),
                rgba(192, 192, 192, 255),
            );
        }
        if let Some(spec) = screen.settings {
            let [x, y, w, h] = settings_rect(width, height);
            batch.fill(atlas, 0.0, 0.0, width, height, rgba(0, 0, 0, 132));
            batch.fill(atlas, x, y, w, h, rgba(22, 22, 22, 255));
            batch.text(
                atlas,
                &option_label(Tab::Hotkeys, "name", spec.0),
                x + 7.0,
                y + 7.0,
                u32::MAX,
                true,
            );
            let binding = state.config.get(Tab::Hotkeys, spec.0);
            for (i, id) in BIND_SETTINGS.iter().enumerate() {
                let y = y + 24.0 + i as f32 * ROW_H;
                batch.text(atlas, &setting_label(id), x + 7.0, y + 6.0, u32::MAX, true);
                let val = &binding["settings"][*id];
                let text = val.as_str().map(Text::literal).unwrap_or_else(|| {
                    Text::tr(
                        if val.as_bool() == Some(true) {
                            "options.on"
                        } else {
                            "options.off"
                        },
                        &[],
                    )
                });
                button(
                    batch,
                    atlas,
                    [x + w - 87.0, y, 80.0, 20.0],
                    &text,
                    true,
                    mouse,
                );
            }
        } else if let Some(lines) = tooltip {
            ui::tooltip(batch, atlas, &lines, mouse);
        }
    }

    pub(super) fn item_scroller_config_scroll(&mut self, amount: f64) {
        let h = self.gui_size().1;
        let state = &mut self.atlas_ports.item_scroller.ui;
        if state.settings.is_some() || state.edit.is_some() || state.capture.is_some() {
            return;
        }
        let max = state.tab.options().len().saturating_sub(row_count(h));
        state.top =
            (state.top as isize - (amount.signum() as isize) * 3).clamp(0, max as isize) as usize;
    }

    fn item_scroller_commit_edit(&mut self) {
        let state = &mut self.atlas_ports.item_scroller;
        let Some(edit) = state.ui.edit.take() else {
            return;
        };
        let value = match edit.spec.1 {
            DefaultValue::Number(..) => match edit.field.value.parse::<u64>() {
                Ok(n) => json!(n),
                Err(_) => return,
            },
            DefaultValue::List(_) => json!(
                edit.field
                    .value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            ),
            _ => return,
        };
        state.config.set(state.ui.tab, edit.spec, &value);
        state.save_config(&Self::game_dir());
    }

    fn item_scroller_commit_chord(&mut self) {
        let state = &mut self.atlas_ports.item_scroller;
        if let Some(spec) = state.ui.capture.take() {
            state.config.rebind(spec.0, &state.ui.chord.join(","));
            state.ui.chord.clear();
            state.save_config(&Self::game_dir());
        }
    }

    pub(super) fn item_scroller_config_key(
        &mut self,
        key: KeyCode,
        pressed: bool,
        text: Option<&str>,
        shortcut: Option<EditShortcut>,
    ) -> bool {
        let state = &self.atlas_ports.item_scroller.ui;
        if state.capture.is_some() {
            if pressed && key == KeyCode::Escape {
                self.atlas_ports.item_scroller.ui.chord.clear();
                self.item_scroller_commit_chord();
            } else if pressed && let Some(name) = key_name(key) {
                let state = &mut self.atlas_ports.item_scroller.ui;
                if !state.chord.contains(&name) {
                    state.chord.push(name);
                }
            } else if !pressed && !state.chord.is_empty() {
                self.item_scroller_commit_chord();
            }
            return true;
        }
        if !pressed {
            return true;
        }
        if state.settings.is_some() {
            if key == KeyCode::Escape {
                self.atlas_ports.item_scroller.ui.settings = None;
            }
            return true;
        }
        if state.edit.is_some() {
            if key == KeyCode::Escape {
                self.atlas_ports.item_scroller.ui.edit = None;
            } else if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
                self.item_scroller_commit_edit();
            } else {
                let (ctrl, shift) = (self.has_control_down(), self.has_shift_down());
                let edit = self.atlas_ports.item_scroller.ui.edit.as_mut().unwrap();
                if let Some(shortcut) = shortcut {
                    edit.field.shortcut(shortcut, &mut self.clipboard);
                } else if !edit.field.key(key, ctrl, shift)
                    && !ctrl
                    && let Some(text) = text
                {
                    if matches!(edit.spec.1, DefaultValue::List(_))
                        || text.chars().all(|c| c.is_ascii_digit())
                    {
                        edit.field.insert_text(text);
                    }
                }
            }
            return true;
        }
        match key {
            KeyCode::Escape => self.native_mod_screen_close(ID),
            KeyCode::PageUp | KeyCode::ArrowUp => self.item_scroller_config_scroll(1.0),
            KeyCode::PageDown | KeyCode::ArrowDown => self.item_scroller_config_scroll(-1.0),
            _ => {}
        }
        true
    }

    pub(super) fn item_scroller_config_mouse(&mut self, mouse: MouseButton, pressed: bool) -> bool {
        let (width, height) = self.gui_size();
        let cursor = self.cursor;
        let shift = self.has_shift_down();
        let state = &mut self.atlas_ports.item_scroller;
        if state.ui.capture.is_some() {
            if pressed {
                let name = mouse_name(mouse);
                if !state.ui.chord.contains(&name) {
                    state.ui.chord.push(name);
                }
            } else if !state.ui.chord.is_empty() {
                self.item_scroller_commit_chord();
            }
            return true;
        }
        if !pressed || !matches!(mouse, MouseButton::Left | MouseButton::Right) {
            return true;
        }
        let reverse = mouse == MouseButton::Right;
        if let Some(spec) = state.ui.settings {
            let [x, y, w, h] = settings_rect(width, height);
            if !hits(cursor, [x, y, w, h]) {
                state.ui.settings = None;
                return true;
            }
            for (i, id) in BIND_SETTINGS.iter().enumerate() {
                if !hits(
                    cursor,
                    [x + w - 87.0, y + 24.0 + i as f32 * ROW_H, 80.0, 20.0],
                ) {
                    continue;
                }
                let mut binding = state.config.get(Tab::Hotkeys, spec.0).clone();
                let value = &mut binding["settings"][*id];
                *value = match *id {
                    "context" => cycle(value, &["ANY", "GUI", "INGAME"], reverse),
                    "activate_on" => cycle(value, &["PRESS", "RELEASE", "BOTH"], reverse),
                    _ => json!(!value.as_bool().unwrap_or(false)),
                };
                state.config.set(Tab::Hotkeys, spec, &binding);
                state.save_config(&Self::game_dir());
                return true;
            }
            return true;
        }
        if let Some(edit) = state.ui.edit.as_mut() {
            let field = &mut edit.field;
            if hits(cursor, [field.x, field.y, field.width, field.height]) {
                field.click(&self.gui.atlas, cursor.0, shift, false);
                return true;
            }
            self.item_scroller_commit_edit();
        }
        let state = &mut self.atlas_ports.item_scroller;
        if let Some((tab, _, _)) = tab_buttons(&self.gui.atlas)
            .into_iter()
            .find(|&(_, rect, _)| hits(cursor, rect))
        {
            state.ui.tab = tab;
            state.ui.top = 0;
            self.audio.play_button_click();
            return true;
        }
        let tab = state.ui.tab;
        let count = row_count(height);
        if hits(cursor, [width - 12.0, ROW_Y, 6.0, height - ROW_Y - 5.0]) {
            let max = tab.options().len().saturating_sub(count);
            state.ui.top =
                ((cursor.1 - ROW_Y) / (height - ROW_Y - 5.0) * max as f32).round() as usize;
            return true;
        }
        for (n, &spec) in tab
            .options()
            .iter()
            .skip(state.ui.top)
            .take(count)
            .enumerate()
        {
            let y = ROW_Y + n as f32 * ROW_H;
            let rect = value_rect(&self.gui.atlas, width, y, tab);
            if hits(cursor, reset_button(&self.gui.atlas, width, y)) {
                state.config.reset(tab, spec);
                state.save_config(&Self::game_dir());
                self.audio.play_button_click();
                return true;
            }
            if !hits(cursor, rect) {
                continue;
            }
            let value = state.config.get(tab, spec.0);
            match spec.1 {
                DefaultValue::Bool(_) => {
                    let value = json!(!value.as_bool().unwrap_or(false));
                    state.config.set(tab, spec, &value);
                    state.save_config(&Self::game_dir());
                }
                DefaultValue::Sort => {
                    let value = cycle(value, SORT_METHODS, reverse);
                    state.config.set(tab, spec, &value);
                    state.save_config(&Self::game_dir());
                }
                DefaultValue::Number(..) | DefaultValue::List(_) => {
                    let [x, y, w, h] = rect;
                    let mut field = EditBox::new(x, y, w, h);
                    let value = if matches!(spec.1, DefaultValue::List(_)) {
                        value
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    } else {
                        value.to_string()
                    };
                    field.max_length = if matches!(spec.1, DefaultValue::List(_)) {
                        4096
                    } else {
                        5
                    };
                    field.set_value(&value);
                    field.select_all();
                    state.ui.edit = Some(Edit { spec, field });
                }
                DefaultValue::Binding(_, _) => {
                    if cursor.0 >= rect[0] + rect[2] - 13.0 {
                        if reverse {
                            let mut binding = value.clone();
                            binding["settings"] = spec.default_value()["settings"].clone();
                            state.config.set(tab, spec, &binding);
                            state.save_config(&Self::game_dir());
                        } else {
                            state.ui.settings = Some(spec);
                        }
                    } else {
                        state.ui.chord.clear();
                        state.ui.capture = Some(spec);
                    }
                }
            }
            self.audio.play_button_click();
            return true;
        }
        true
    }
}

fn cycle(value: &Value, choices: &[&str], reverse: bool) -> Value {
    let i = choices
        .iter()
        .position(|&s| Some(s) == value.as_str())
        .unwrap_or(0);
    json!(choices[(i + if reverse { choices.len() - 1 } else { 1 }) % choices.len()])
}

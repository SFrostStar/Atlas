//! The original two-tab Not Enough Animations configuration layout.
use super::{Field, Game, HudAtlas, HudBatch, Kind, State, Text, Value, hit, rgba, tr, ui};
use atlas_client::{atlas::graphics_style, items::ItemStack, mobs::nea::ID, widgets};
use winit::keyboard::KeyCode;

const ROW: f32 = 19.0;
const TITLE: u32 = rgba(188, 188, 188, 255);
const TAB_ICONS: [&str; 2] = ["minecraft:filled_map", "minecraft:torch"];

#[derive(Clone, Copy)]
struct Panel {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Panel {
    fn new(width: f32, height: f32) -> Self {
        let w = (width - 12.0).clamp(80.0, 358.0);
        let h = (height - 12.0).clamp(90.0, 246.0);
        Self {
            x: ((width - w) / 2.0).floor(),
            y: ((height - h) / 2.0).floor(),
            w,
            h,
        }
    }

    fn tabs(self, state: &State, atlas: &HudAtlas) -> [[f32; 4]; 2] {
        let categories = &state.definition.as_ref().unwrap().categories;
        let first = HudBatch::text_width(atlas, &categories[0].label) + 28.0;
        let second = HudBatch::text_width(atlas, &categories[1].label) + 28.0;
        [
            [self.x + 7.0, self.y + 23.0, first, 20.0],
            [self.x + 8.0 + first, self.y + 23.0, second, 20.0],
        ]
    }

    fn content(self) -> [f32; 4] {
        [self.x + 7.0, self.y + 43.0, self.w - 18.0, self.h - 66.0]
    }

    fn search(self) -> [f32; 4] {
        let [x, y, w, h] = self.content();
        [x, y + h - 40.0, w, 20.0]
    }

    fn list(self, item_tab: bool) -> [f32; 4] {
        let [x, y, w, h] = self.content();
        let inset = if item_tab { 2.0 } else { 4.0 };
        let height = ((h - if item_tab { 40.0 } else { 0.0 } - 2.0 * inset) / ROW)
            .floor()
            .max(1.0)
            * ROW;
        [x + 4.0, y + inset, w - 16.0, height]
    }

    fn footer(self) -> [[f32; 4]; 2] {
        [
            [self.x + 7.0, self.y + self.h - 23.0, 48.0, 16.0],
            [self.x + self.w - 55.0, self.y + self.h - 23.0, 48.0, 16.0],
        ]
    }
}

fn item_id(field: &Field) -> Option<&str> {
    field
        .path
        .starts_with("/holdingItemChoices/")
        .then(|| field.tooltip[0].as_str())
}

fn matching(state: &State) -> Vec<&Field> {
    let fields = &state.definition.as_ref().unwrap().categories[state.category].fields;
    let query = if state.category == 1 {
        state.search.value.to_lowercase()
    } else {
        String::new()
    };
    fields
        .iter()
        .filter(|field| {
            query.is_empty()
                || format!("{} {}", item_id(field).unwrap_or(""), field.label)
                    .to_lowercase()
                    .contains(&query)
        })
        .collect()
}

fn fill(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    batch.fill(atlas, x, y, w, h, color);
}

fn frame(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], opacity: u8) {
    let [x, y, w, h] = rect;
    let black = rgba(0, 0, 0, 255);
    fill(batch, atlas, [x, y, w, 1.0], black);
    fill(batch, atlas, [x, y + h - 1.0, w, 1.0], black);
    fill(batch, atlas, [x, y + 1.0, 1.0, h - 2.0], black);
    fill(batch, atlas, [x + w - 1.0, y + 1.0, 1.0, h - 2.0], black);
    fill(
        batch,
        atlas,
        [x + 1.0, y + 1.0, w - 2.0, h - 2.0],
        rgba(0, 0, 0, opacity),
    );
}

fn control(field: &Field, atlas: &HudAtlas, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    match field.kind {
        Kind::Enum { .. } => {
            let offset = (HudBatch::text_width(atlas, &field.label) / 4.7).floor() * 5.0;
            let offset = offset.min(w - 45.0).max(0.0);
            [x + offset, y, 103.0_f32.min(w - offset), 18.0]
        }
        Kind::Float { .. } => [x, y, 180.0_f32.min(w), 18.0],
        _ => [x, y, w, h],
    }
}

fn button(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], label: &Text, hover: bool) {
    widgets::record(&label.plain(), rect, true);
    graphics_style::button(batch, atlas, rect, label, (hover, true, false));
}

fn step_slider(state: &mut State, field: &Field, value: f64) {
    if let Kind::Float { min, max, step, .. } = field.kind {
        let value = (min + ((value - min) / step).round() * step).clamp(min, max);
        state.set(&field.path, Value::from(value));
    }
}

impl Game<'_> {
    pub(super) fn nea_config_active(&self) -> bool {
        self.atlas_ports.config_ui.id == ID
    }

    pub(super) fn nea_config_render(&mut self, batch: &mut HudBatch) {
        self.native_apply_screen_blur();
        self.render_transparent_background("atlas_config", batch);
        let mut state = std::mem::take(&mut self.atlas_ports.config_ui);
        let panel = Panel::new(batch.width, batch.height);
        let atlas = &self.gui.atlas;
        let (mx, my) = self.cursor;
        let definition = state.definition.as_ref().unwrap();
        let item_tab = state.category == 1;
        let [lx, ly, lw, lh] = panel.list(item_tab);
        let rows = matching(&state).len();
        let total = rows as f32 * ROW;
        state.scroll = state.scroll.clamp(0.0, (total - lh).max(0.0));

        frame(batch, atlas, [panel.x, panel.y, panel.w, panel.h], 122);
        batch.text(
            atlas,
            &definition.title,
            panel.x + 8.0,
            panel.y + 6.0,
            TITLE,
            true,
        );
        frame(batch, atlas, panel.content(), 122);
        for (i, rect) in panel.tabs(&state, atlas).into_iter().enumerate() {
            let [x, y, _, _] = rect;
            let selected = i == state.category;
            let label = &definition.categories[i].label;
            widgets::record_as(label, rect, true, widgets::Kind::Tab(selected));
            frame(batch, atlas, rect, if selected { 186 } else { 122 });
            self.draw_item_model(batch, &ItemStack::new(TAB_ICONS[i], 1), x + 6.0, y + 3.0);
            batch.text(
                atlas,
                label,
                x + 23.0,
                y + 8.0,
                if selected {
                    rgba(238, 238, 238, 255)
                } else {
                    rgba(119, 119, 119, 255)
                },
                true,
            );
        }
        if item_tab {
            [
                state.search.x,
                state.search.y,
                state.search.width,
                state.search.height,
            ] = panel.search();
            state.search.focused = state.focus.as_deref() == Some("search");
            state.search.draw(batch, atlas, None);
        }

        let mut tooltip = Vec::new();
        let first = (state.scroll / ROW) as usize;
        for (i, field) in matching(&state)
            .into_iter()
            .skip(first)
            .take((lh / ROW) as usize)
            .enumerate()
        {
            let y = ly + i as f32 * ROW;
            let row = [lx, y, lw, ROW];
            let rect = control(field, atlas, row);
            let focused = state.focus.as_deref() == Some(field.path.as_str());
            let hover = hit(row, mx, my);
            match field.kind {
                Kind::Bool => {
                    widgets::record(&field.label, row, true);
                    let selected = state
                        .draft
                        .pointer(&field.path)
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let icon = match (selected, focused) {
                        (true, true) => "gui/sprites/widget/checkbox_selected_highlighted",
                        (true, false) => "gui/sprites/widget/checkbox_selected",
                        (false, true) => "gui/sprites/widget/checkbox_highlighted",
                        (false, false) => "gui/sprites/widget/checkbox",
                    };
                    if atlas.sprites.contains_key(icon) {
                        batch.sprite_scaled(atlas, icon, lx, y, 18.0, 18.0, u32::MAX);
                    } else {
                        frame(batch, atlas, [lx, y, 18.0, 18.0], 122);
                        if selected {
                            batch.text(atlas, "✓", lx + 4.0, y + 4.0, u32::MAX, false);
                        }
                    }
                    let mut label_x = lx + 22.0;
                    if let Some(id) = item_id(field) {
                        self.draw_item_model(batch, &ItemStack::new(id, 1), label_x, y + 1.0);
                        label_x += 18.0;
                    }
                    batch.text(atlas, &field.label, label_x, y + 6.0, TITLE, false);
                }
                Kind::Enum { .. } => {
                    batch.text(atlas, &field.label, lx + 2.0, y + 6.0, TITLE, false);
                    button(
                        batch,
                        atlas,
                        rect,
                        &Text::literal(state.value_label(field)),
                        focused || hit(rect, mx, my),
                    );
                }
                Kind::Float { min, max, .. } => {
                    let value = state
                        .draft
                        .pointer(&field.path)
                        .and_then(Value::as_f64)
                        .unwrap_or(min);
                    let display = format!("{value:.2}");
                    let display = display.trim_end_matches('0').trim_end_matches('.');
                    let position = ((value - min) / (max - min)) as f32;
                    widgets::record_as(
                        &field.label,
                        rect,
                        true,
                        widgets::Kind::Slider {
                            value: position,
                            track: [rect[0], rect[2]],
                        },
                    );
                    graphics_style::slider(
                        batch,
                        atlas,
                        rect,
                        &Text::literal(format!("{}: {display}", field.label)),
                        position,
                        (focused || hit(rect, mx, my), true),
                    );
                }
                Kind::Label => {
                    batch.text(atlas, &field.label, lx + 3.0, y + 6.0, TITLE, false);
                }
                _ => (),
            }
            if hover {
                tooltip = field.tooltip.iter().map(Text::literal).collect();
            }
        }
        if total > lh {
            widgets::scroll_area(panel.list(item_tab), state.scroll, total - lh);
            ui::scrollbar_sprites(
                batch,
                atlas,
                lx + lw + 4.0,
                ly,
                ly + lh,
                total,
                state.scroll,
            );
        }
        let [done, reset] = panel.footer();
        button(
            batch,
            atlas,
            done,
            &tr("gui.done"),
            hit(done, mx, my) || state.focus.as_deref() == Some("done"),
        );
        button(
            batch,
            atlas,
            reset,
            &tr("controls.reset"),
            hit(reset, mx, my) || state.focus.as_deref() == Some("reset"),
        );
        if let Some(error) = state.error.as_ref() {
            batch.text(
                atlas,
                error,
                panel.x + 62.0,
                done[1] + 4.0,
                rgba(255, 115, 100, 255),
                true,
            );
        }
        if !tooltip.is_empty() {
            ui::tooltip(batch, atlas, &tooltip, self.cursor);
        }
        self.atlas_ports.config_ui = state;
    }

    fn nea_panel(&self) -> Option<Panel> {
        let renderer = self.renderer.as_ref()?;
        let batch = HudBatch::new([renderer.config.width, renderer.config.height]);
        Some(Panel::new(batch.width, batch.height))
    }

    fn nea_config_commit(&mut self, close: bool) {
        let draft = self.atlas_ports.config_ui.draft.clone();
        match self.atlas_config_apply(ID, draft.clone()) {
            Ok(()) if close => self.atlas_config_close(),
            Ok(()) => {
                self.atlas_ports.config_ui.original = draft;
                self.atlas_ports.config_ui.error = None;
            }
            Err(error) => self.atlas_ports.config_ui.error = Some(error),
        }
    }

    fn nea_activate(&mut self, path: &str) {
        match path {
            "done" => self.nea_config_commit(true),
            "reset" => {
                let state = &mut self.atlas_ports.config_ui;
                state.draft = state.defaults.clone();
                self.nea_config_commit(false);
            }
            "settings" | "items" => {
                let state = &mut self.atlas_ports.config_ui;
                state.category = usize::from(path == "items");
                state.scroll = 0.0;
                state.dragging = None;
            }
            _ => {
                let state = &self.atlas_ports.config_ui;
                let Some(field) = matching(state)
                    .into_iter()
                    .find(|field| field.path == path)
                    .cloned()
                else {
                    return;
                };
                if let Kind::Float { .. } = field.kind {
                    self.atlas_ports.config_ui.dragging = Some(path.into());
                    self.nea_config_drag();
                } else {
                    self.atlas_config_field_press(&field, [0.0; 4], 0);
                    if item_id(&field).is_some() {
                        self.nea_config_commit(false);
                    }
                }
            }
        }
    }

    pub(super) fn nea_config_mouse(&mut self, button: i32, pressed: bool) {
        if !pressed {
            self.atlas_ports.config_ui.dragging = None;
            return;
        }
        if button != 0 {
            return;
        }
        let Some(panel) = self.nea_panel() else {
            return;
        };
        let state = &mut self.atlas_ports.config_ui;
        let (mx, my) = self.cursor;
        let atlas = &self.gui.atlas;
        let target = if let Some(i) = panel
            .tabs(state, atlas)
            .iter()
            .position(|&rect| hit(rect, mx, my))
        {
            Some(["settings", "items"][i].to_owned())
        } else if let Some(i) = panel.footer().iter().position(|&rect| hit(rect, mx, my)) {
            Some(["done", "reset"][i].to_owned())
        } else if state.category == 1 && hit(panel.search(), mx, my) {
            state.focus = Some("search".into());
            state.search.focused = true;
            state.search.click(atlas, mx, false, false);
            return;
        } else {
            let rect @ [x, y, w, h] = panel.list(state.category == 1);
            if hit([x + w, y, 8.0, h], mx, my) {
                state.dragging = Some("scrollbar".into());
                self.nea_config_drag();
                return;
            }
            if hit(rect, mx, my) {
                let i = ((my - y) / ROW) as usize;
                matching(state)
                    .into_iter()
                    .nth((state.scroll / ROW) as usize + i)
                    .filter(|field| {
                        !matches!(field.kind, Kind::Label)
                            && hit(
                                control(field, atlas, [x, y + i as f32 * ROW, w, ROW]),
                                mx,
                                my,
                            )
                    })
                    .map(|field| field.path.clone())
            } else {
                None
            }
        };
        state.focus = target.clone();
        if let Some(path) = target {
            self.nea_activate(&path);
        }
    }

    pub(super) fn nea_config_scroll(&mut self, delta: f32) {
        let Some(panel) = self.nea_panel() else {
            return;
        };
        let state = &mut self.atlas_ports.config_ui;
        let [x, y, w, h] = panel.list(state.category == 1);
        let (mx, my) = self.cursor;
        if hit([x - 4.0, y - 4.0, w + 16.0, h + 8.0], mx, my) {
            let max = (matching(state).len() as f32 * ROW - h).max(0.0);
            state.scroll = (state.scroll - delta.signum() * ROW).clamp(0.0, max);
        }
    }

    pub(super) fn nea_config_drag(&mut self) {
        let Some(panel) = self.nea_panel() else {
            return;
        };
        let state = &mut self.atlas_ports.config_ui;
        let Some(path) = state.dragging.clone() else {
            return;
        };
        let [x, y, w, h] = panel.list(state.category == 1);
        if path == "scrollbar" {
            let max = (matching(state).len() as f32 * ROW - h).max(0.0);
            state.scroll = (((self.cursor.1 - y) / h).clamp(0.0, 1.0) * max / ROW).round() * ROW;
            return;
        }
        let Some(field) = matching(state)
            .into_iter()
            .find(|field| field.path == path)
            .cloned()
        else {
            return;
        };
        if let Kind::Float { min, max, .. } = field.kind {
            let rect = control(&field, &self.gui.atlas, [x, y, w, ROW]);
            let value =
                min + (max - min) * f64::from(ui::slider_value(rect[0], rect[2], self.cursor.0));
            step_slider(state, &field, value);
        }
    }

    pub(super) fn nea_config_key(&mut self, key: KeyCode, ctrl: bool, shift: bool) {
        if key == KeyCode::Escape {
            self.nea_config_commit(true);
            return;
        }
        let panel = self.nea_panel();
        let state = &mut self.atlas_ports.config_ui;
        if key == KeyCode::Tab {
            let mut targets = vec!["settings".to_owned(), "items".into()];
            let rows = matching(state);
            targets.extend(
                rows.iter()
                    .filter(|field| !matches!(field.kind, Kind::Label))
                    .map(|field| field.path.clone()),
            );
            if state.category == 1 {
                targets.push("search".into());
            }
            targets.extend(["done".into(), "reset".into()]);
            let current = state
                .focus
                .as_ref()
                .and_then(|focus| targets.iter().position(|path| path == focus));
            let next = match current {
                Some(i) if shift => (i + targets.len() - 1) % targets.len(),
                Some(i) => (i + 1) % targets.len(),
                None if shift => targets.len() - 1,
                None => 0,
            };
            if let Some(panel) = panel
                && let Some(i) = rows.iter().position(|field| field.path == targets[next])
            {
                let h = panel.list(state.category == 1)[3];
                let y = i as f32 * ROW;
                state.scroll = state.scroll.clamp((y + ROW - h).max(0.0), y);
            }
            state.focus = Some(targets[next].clone());
        } else if state.focus.as_deref() == Some("search") {
            let before = state.search.value.clone();
            state.search.key(key, ctrl, shift);
            if before != state.search.value {
                state.scroll = 0.0;
            }
        } else if let Some(path) = state.focus.clone() {
            if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space)
                && !matching(state)
                    .iter()
                    .any(|field| field.path == path && matches!(field.kind, Kind::Float { .. }))
            {
                self.nea_activate(&path);
            } else if matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
                && let Some(field) = matching(state)
                    .into_iter()
                    .find(|field| field.path == path)
                    .cloned()
                && let Kind::Float { min, step, .. } = field.kind
            {
                let value = state
                    .draft
                    .pointer(&path)
                    .and_then(Value::as_f64)
                    .unwrap_or(min);
                let sign = if key == KeyCode::ArrowLeft { -1.0 } else { 1.0 };
                step_slider(state, &field, value + step * sign);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_panel_positions_the_search_below_items_and_done_left_of_reset() {
        let panel = Panel::new(640.0, 360.0);
        assert_eq!(panel.content(), [148.0, 100.0, 340.0, 180.0]);
        assert_eq!(panel.search(), [148.0, 240.0, 340.0, 20.0]);
        assert_eq!(
            panel.footer(),
            [[148.0, 280.0, 48.0, 16.0], [444.0, 280.0, 48.0, 16.0]]
        );
    }
}

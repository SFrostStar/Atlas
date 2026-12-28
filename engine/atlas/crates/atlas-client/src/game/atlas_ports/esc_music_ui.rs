//! Pause menu bar based on ESC Music Controller 1.0.0, AntiJOPA (MIT).
use super::{
    Game,
    esc_music::{Artwork, Command, ID, Track},
};
use crate::game::Screen;
use atlas_client::{
    hud::{HudBatch, TextureFlags, pictures::Picture},
    hud_kit::motion::bezier,
    lang,
    ui_theme::{Face, Ui, color},
    widgets,
};
use std::{
    borrow::Cow,
    io::Cursor,
    sync::{Arc, OnceLock},
    time::Instant,
};
use winit::{event::MouseButton, keyboard::KeyCode};

type Bounds = [f32; 4];

const PILL_W: f32 = 172.0;
const PILL_H: f32 = 37.0;
const CARD_W: f32 = 372.0;
const CARD_H: f32 = 172.0;
const CARD_SCALE: f32 = 0.78;
const PILL_SCALE: f32 = 0.93;
const MIN_WIDTH: f32 = 224.0;
const CSS_EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
const SHAPE_EASE: [f32; 4] = [0.32, 1.28, 0.5, 1.0];
const PLAYBACK: [(u8, Command); 4] = [
    (20, Command::Previous),
    (21, Command::Toggle),
    (22, Command::Next),
    (25, Command::RepeatOne),
];
const SEEK_ID: u8 = 23;
const PILL_ID: u8 = 24;
#[derive(Default)]
pub(super) struct State {
    seek_fraction: Option<f64>,
    title: String,
    title_since: Option<Instant>,
    reveal: Reveal,
    last_frame: Option<Instant>,
    beat_time: f32,
    seek_hover: f32,
    pinned: bool,
    keyboard: bool,
}

#[derive(Default)]
struct Reveal {
    opened: bool,
    since: Option<Instant>,
    from: [f32; 3],
    values: [f32; 3],
}

impl Reveal {
    fn update(&mut self, opened: bool, now: Instant) {
        if let Some(since) = self.since {
            self.values = reveal_values(
                self.from,
                self.opened,
                now.duration_since(since).as_secs_f32(),
            );
        }
        if self.opened != opened {
            self.from = self.values;
            self.since = Some(now);
            self.opened = opened;
        }
    }

    fn interactive(&self) -> bool {
        self.values[0] >= 0.90 && self.values[2] >= 0.52
    }
}

fn reveal_values(from: [f32; 3], opened: bool, seconds: f32) -> [f32; 3] {
    let target = if opened { 1.0 } else { 0.0 };
    let ease = |delay, duration| bezier(CSS_EASE, (seconds - delay) / duration);
    let channels = [
        bezier(SHAPE_EASE, seconds / 0.6),
        if opened {
            ease(0.0, 0.1)
        } else {
            ease(0.12, 0.2)
        },
        if opened {
            ease(0.2, 0.3)
        } else {
            ease(0.0, 0.15)
        },
    ];
    std::array::from_fn(|i| from[i] + (target - from[i]) * channels[i])
}

struct Layout {
    gui_per_dp: f32,
    pill: Bounds,
    card: Bounds,
    cover: Bounds,
    buttons: [Bounds; 4],
    caption: Bounds,
    rail: Bounds,
    stacked: bool,
}

impl Layout {
    fn new(batch: &HudBatch, pause_bottom: f32, duration: u64) -> Self {
        let reference_density = Ui::reference_density(batch);
        let (width_px, height_px) = (batch.width * batch.scale, batch.height * batch.scale);
        let bottom_px = height_px - 14.0 * reference_density;
        let space_px = bottom_px - pause_bottom * batch.scale - 9.0 * reference_density;
        let full_density = reference_density
            .min((width_px - 24.0) / CARD_W)
            .min(space_px / CARD_H);
        let stacked = full_density >= 0.76;
        let open_scale = if stacked { CARD_SCALE } else { PILL_SCALE };
        let density = open_scale
            * if stacked {
                full_density
            } else {
                reference_density
            };
        let pill_scale = PILL_SCALE / open_scale;
        let (pill_w, pill_h) = (PILL_W * pill_scale, PILL_H * pill_scale);
        let gui_per_dp = density / batch.scale;
        let w = width_px / density;
        let width = if stacked {
            CARD_W
        } else {
            (width_px / reference_density - 20.0).clamp(0.0, 300.0)
        };
        let x = (w - width) / 2.0;
        let height = if stacked { CARD_H } else { 38.0 };
        let top = !stacked && space_px / density < height;
        let bottom = bottom_px / density;
        let y = if top { 1.0 } else { bottom - height };
        let pill_y = if top { y } else { bottom - pill_h };
        let time_width = if stacked { 68.0 } else { 48.0 };
        let time_width = time_width + if duration >= 3_600_000 { 12.0 } else { 0.0 };
        let right_controls = x + width - 119.0;
        Self {
            gui_per_dp,
            pill: [(w - pill_w) / 2.0, pill_y, pill_w, pill_h],
            card: [x, y, width, height],
            cover: if stacked {
                [x + 26.0, y + 22.0, 60.0, 60.0]
            } else {
                [x + 9.0, y + 2.0, 22.0, 22.0]
            },
            buttons: if stacked {
                [
                    [x + 91.0, y + 118.0, 44.0, 44.0],
                    [x + 164.0, y + 118.0, 44.0, 44.0],
                    [x + 237.0, y + 118.0, 44.0, 44.0],
                    [x + 318.0, y + 126.0, 28.0, 28.0],
                ]
            } else {
                std::array::from_fn(|i| [right_controls + i as f32 * 28.0, y + 1.0, 26.0, 24.0])
            },
            caption: if stacked {
                [x + 100.0, y + 30.5, 209.0, 22.0]
            } else {
                [x + 38.0, y + 1.0, right_controls - x - 43.0, 13.0]
            },
            rail: if stacked {
                [x + time_width, y + 96.0, width - 2.0 * time_width, 16.0]
            } else {
                [x + time_width, y + 27.0, width - 2.0 * time_width, 8.0]
            },
            stacked,
        }
    }

    fn visible(&self) -> bool {
        self.card[2] >= MIN_WIDTH
    }

    fn to_gui(&self, bounds: Bounds) -> Bounds {
        bounds.map(|value| value * self.gui_per_dp)
    }

    fn cursor(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x / self.gui_per_dp, y / self.gui_per_dp)
    }

    fn panel(&self, expansion: f32) -> Bounds {
        std::array::from_fn(|i| self.pill[i] + (self.card[i] - self.pill[i]) * expansion)
    }

    fn seek_target(&self) -> Bounds {
        self.rail
    }

    fn seek_fraction(&self, x: f32) -> f64 {
        f64::from(((x - self.rail[0]) / self.rail[2]).clamp(0.0, 1.0))
    }
}

fn position(track: &Track, now: Instant) -> u64 {
    let elapsed = if track.playing {
        now.saturating_duration_since(track.sampled_at).as_millis() as u64
    } else {
        0
    };
    track
        .position_ms
        .saturating_add(elapsed)
        .min(track.duration_ms)
}

fn time_label(ms: u64) -> String {
    let seconds = ms / 1000;
    let hours = seconds / 3600;
    let minutes = seconds / 60 % 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn seek_position(fraction: f64, duration: u64) -> u64 {
    // The reference bridge accepts seconds rounded to two decimal places.
    let ten_ms_steps = (fraction * duration as f64 / 10.0).round() as u64;
    ten_ms_steps.saturating_mul(10).min(duration)
}

fn marquee_offset(overflow: f32, elapsed: f32) -> f32 {
    if overflow <= 0.0 {
        return 0.0;
    }
    let forward = overflow / 22.0;
    let back = (overflow / 44.0).max(0.2);
    let moving = elapsed % (2.0 + forward + 0.75 + back) - 2.0;
    if moving < forward {
        moving.max(0.0) * 22.0
    } else {
        let t = ((moving - forward - 0.75) / back).clamp(0.0, 1.0);
        overflow * (1.0 - t * t * (3.0 - 2.0 * t))
    }
}

fn contains([x, y, w, h]: Bounds, point: (f32, f32)) -> bool {
    point.0 >= x && point.0 <= x + w && point.1 >= y && point.1 <= y + h
}

fn clipped_line(
    ui: &mut Ui<'_>,
    face: Face,
    size: f32,
    [x, y, w, h]: Bounds,
    text: &str,
    ink: u32,
    scroll: f32,
) {
    let start = ui.batch.vertices.len();
    let measured = ui.text_line(face, size, h, x - scroll, y, ink, text);
    let scale = ui.density / ui.batch.scale;
    let (left, right) = (x * scale, (x + w) * scale);
    ui.batch
        .clip_since(start, left, y * scale, right, (y + h) * scale);
    if measured > w {
        let fade = 7.0 * scale;
        for vertex in &mut ui.batch.vertices[start..] {
            let x = vertex.pos[0];
            let mut opacity = 1.0;
            if scroll > 0.5 {
                opacity = ((x - left) / fade).clamp(0.0, 1.0);
            }
            if measured - scroll > w + 0.5 {
                opacity *= ((right - x) / fade).clamp(0.0, 1.0);
            }
            vertex.color = color::with_alpha(vertex.color, opacity);
        }
    }
}

fn draw_picture(ui: &mut Ui<'_>, picture: &Arc<Picture>, rect: Bounds, tint: u32) {
    let scale = ui.density / ui.batch.scale;
    ui.batch
        .draw_picture(picture.clone(), rect.map(|value| value * scale), tint);
}

fn media_icons() -> &'static [Arc<Picture>; 5] {
    static ICONS: OnceLock<[Arc<Picture>; 5]> = OnceLock::new();
    ICONS.get_or_init(|| {
        const SIDE: usize = 120;
        let mut reader =
            png::Decoder::new(Cursor::new(include_bytes!("assets/esc-music-icons.png")))
                .read_info()
                .expect("bundled music icons");
        let mut sheet = vec![0; reader.output_buffer_size().expect("valid music icon size")];
        let info = reader
            .next_frame(&mut sheet)
            .expect("valid music icon pixels");
        assert_eq!(
            (info.width, info.height, info.color_type),
            ((5 * SIDE) as u32, SIDE as u32, png::ColorType::Rgba)
        );
        std::array::from_fn(|index| {
            let start = index * SIDE * 4;
            let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
            for row in sheet.chunks_exact(5 * SIDE * 4) {
                pixels.extend_from_slice(&row[start..start + SIDE * 4]);
            }
            Picture::rgba(
                SIDE as u32,
                SIDE as u32,
                pixels,
                TextureFlags {
                    blur: true,
                    clamp: true,
                },
            )
            .expect("valid music icon dimensions")
        })
    })
}

fn media_icon(
    ui: &mut Ui<'_>,
    rect: Bounds,
    control: usize,
    playing: bool,
    ink: u32,
    compact: bool,
) {
    let [x, y, w, h] = rect;
    let (index, size) = match control {
        0 => (0, 30.0),
        1 => (if playing { 2 } else { 1 }, 36.0),
        2 => (3, 30.0),
        _ => (4, 18.0),
    };
    let size = if compact { size * 0.59 } else { size };
    draw_picture(
        ui,
        &media_icons()[index],
        [x + (w - size) / 2.0, y + (h - size) / 2.0, size, size],
        ink,
    );
}

fn equalizer(ui: &mut Ui<'_>, [x, y, width, height]: Bounds, seconds: f32, ink: u32) {
    let scale = width / 23.0;
    let cycles = [
        (1.0, 0.0),
        (0.8, 0.45),
        (1.2, 0.75),
        (0.9, 0.2),
        (1.05, 0.6),
    ];
    for (i, (length, offset)) in cycles.into_iter().enumerate() {
        let phase = ((seconds + offset) / length).fract();
        let amplitude = 0.625 - 0.375 * (phase * std::f32::consts::TAU).cos();
        let bar = height * amplitude;
        ui.rounded(
            x + i as f32 * 5.0 * scale,
            y + (height - bar) / 2.0,
            3.0 * scale,
            bar,
            2.0 * scale,
            ink,
        );
    }
}

fn draw_shell(ui: &mut Ui<'_>, [x, y, w, h]: Bounds, expansion: f32, pill_scale: f32) {
    let opened = expansion.clamp(0.0, 1.0);
    let compact = (1.0 - opened) * pill_scale;
    let radius = 19.0 * compact + 42.0 * opened;
    let drop = 8.0 * compact + 24.0 * opened;
    let blur = 12.0 * compact + 25.0 * opened;
    for (spread, alpha) in [(1.0, 6), (0.75, 9), (0.50, 13), (0.25, 19), (0.05, 25)] {
        let grow = blur * spread;
        ui.rounded(
            x - grow,
            y + drop - grow,
            w + 2.0 * grow,
            h + 2.0 * grow,
            radius + grow,
            color::hex(0, alpha),
        );
    }
    ui.rounded(x, y, w, h, radius, color::hex(0, 255));
}

fn media_focus(id: u8) -> bool {
    matches!(id, PILL_ID | SEEK_ID) || PLAYBACK.iter().any(|(other, _)| *other == id)
}

impl Game<'_> {
    fn atlas_esc_music_visible(&self) -> bool {
        self.screen == Screen::Paused && self.atlas_port_on(ID) && !self.prompt_open()
    }

    pub(in crate::game) fn atlas_esc_music_render(&mut self, batch: &mut HudBatch) {
        if !self.atlas_esc_music_visible() {
            let state = &mut self.atlas_ports.esc_music_ui;
            state.title_since = None;
            state.last_frame = None;
            state.reveal = Reveal::default();
            state.beat_time = 0.0;
            state.seek_hover = 0.0;
            state.pinned = false;
            state.keyboard = false;
            state.seek_fraction = None;
            return;
        }
        self.atlas_ports.esc_music.poll();
        let (layout, duration) = self.atlas_esc_music_layout(batch);
        if !layout.visible() {
            return;
        }
        let playing = self.atlas_ports.esc_music.playing();
        let track = self.atlas_ports.esc_music.track();
        let state = &mut self.atlas_ports.esc_music_ui;
        if self.drag_button != Some(MouseButton::Left) {
            state.seek_fraction = None;
        }
        let now = Instant::now();
        let elapsed = state
            .last_frame
            .replace(now)
            .map_or(0.0, |last| now.duration_since(last).as_secs_f32().min(0.05));
        let cursor = layout.cursor(self.cursor);
        let hovered = contains(layout.panel(state.reveal.values[0]), cursor);
        let opened = hovered
            || state.pinned
            || state.seek_fraction.is_some()
            || (state.keyboard && self.pause_focus.is_some_and(media_focus));
        state.reveal.update(opened, now);
        let [expansion, mini_hidden, alpha] = state.reveal.values;
        let controls_visible = state.reveal.interactive();
        if playing {
            state.beat_time += elapsed;
        }
        let current = state.seek_fraction.map_or_else(
            || track.map_or(0, |track| position(track, now)),
            |fraction| (fraction * duration as f64) as u64,
        );
        let density = layout.gui_per_dp * batch.scale;
        let mut ui = Ui::with_density(&self.gui.atlas, batch, self.cursor, density);
        let panel = layout.panel(expansion);
        let pill_scale = layout.pill[3] / PILL_H;
        draw_shell(&mut ui, panel, expansion, pill_scale);
        let artwork = match track.and_then(|track| track.cover.as_deref()) {
            Some(cover) => cover,
            None => Artwork::fallback(),
        };

        let title = track.map_or_else(
            || Cow::Owned(lang::get("atlas.esc_music.no_track")),
            |track| {
                if track.title.trim().is_empty() {
                    Cow::Owned(lang::get("atlas.esc_music.unknown_track"))
                } else {
                    Cow::Borrowed(track.title.as_str())
                }
            },
        );
        if state.title != title.as_ref() {
            state.title = title.into_owned();
            state.title_since = Some(now);
        }
        let since = *state.title_since.get_or_insert(now);
        if mini_hidden < 1.0 {
            let [x, y, w, h] = panel;
            let compact_alpha = 1.0 - mini_hidden;
            let cover = 25.0 * pill_scale;
            let bars_h = 15.0 * pill_scale;
            draw_picture(
                &mut ui,
                &artwork.compact,
                [x + 6.0 * pill_scale, y + (h - cover) / 2.0, cover, cover],
                color::with_alpha(u32::MAX, compact_alpha),
            );
            equalizer(
                &mut ui,
                [
                    x + w - 39.0 * pill_scale,
                    y + (h - bars_h) / 2.0,
                    23.0 * pill_scale,
                    bars_h,
                ],
                state.beat_time,
                color::with_alpha(artwork.accent, compact_alpha),
            );
        }
        if !controls_visible {
            let label = lang::get("atlas.esc_music.controls");
            let target = layout.to_gui(panel);
            widgets::record(&label, target, true);
            widgets::target(target);
            widgets::narratable(|| {
                widgets::Narratable::button(label, target, true).hovered(hovered)
            });
            widgets::widget_cursor(hovered, true);
        }
        if alpha <= 0.0 {
            ui.finish();
            return;
        }
        let content_start = ui.batch.vertices.len();
        draw_picture(
            &mut ui,
            if layout.stacked {
                &artwork.full
            } else {
                &artwork.compact
            },
            layout.cover,
            color::with_alpha(u32::MAX, alpha),
        );
        if layout.stacked {
            let [x, y, _, _] = layout.card;
            equalizer(
                &mut ui,
                [x + 323.0, y + 40.0, 23.0, 24.0],
                state.beat_time,
                color::with_alpha(artwork.accent, alpha),
            );
        }
        let title_size = if layout.stacked { 17.0 } else { 12.0 };
        let overflow = ui.measure(Face::SemiBold, title_size, &state.title) - layout.caption[2];
        clipped_line(
            &mut ui,
            Face::SemiBold,
            title_size,
            layout.caption,
            &state.title,
            color::with_alpha(u32::MAX, alpha),
            marquee_offset(overflow, now.duration_since(since).as_secs_f32()),
        );
        if let Some(track) = track {
            let artist = if track.artist.trim().is_empty() {
                Cow::Owned(lang::get("atlas.esc_music.unknown_artist"))
            } else {
                Cow::Borrowed(track.artist.as_str())
            };
            let [x, y, w, h] = layout.caption;
            clipped_line(
                &mut ui,
                Face::Regular,
                if layout.stacked { 15.0 } else { 9.0 },
                [
                    x,
                    y + h + if layout.stacked { 1.0 } else { 0.0 },
                    w,
                    if layout.stacked { 20.0 } else { 10.0 },
                ],
                &artist,
                color::with_alpha(color::hex(0xffffff, 140), alpha),
                0.0,
            );
        }

        let names = [
            "atlas.esc_music.previous",
            if playing {
                "atlas.esc_music.pause"
            } else {
                "atlas.esc_music.play"
            },
            "atlas.esc_music.next",
            if track.is_some_and(|track| track.repeat_one) {
                "atlas.esc_music.repeat_one_on"
            } else {
                "atlas.esc_music.repeat_one"
            },
        ];
        for (i, (rect, name)) in layout.buttons.into_iter().zip(names).enumerate() {
            let enabled = track.is_some_and(|track| i != 3 || track.can_repeat);
            let active = controls_visible && enabled;
            let hovered = active && contains(rect, cursor);
            let focused = active && self.pause_focus == Some(PLAYBACK[i].0);
            let label = lang::get(name);
            let target = layout.to_gui(rect);
            if controls_visible {
                widgets::record(&label, target, active);
                widgets::narratable(|| {
                    widgets::Narratable::button(label, target, active)
                        .hovered(hovered)
                        .focused(focused)
                });
            }
            if active {
                widgets::target(target);
                widgets::widget_cursor(hovered, true);
            }
            if focused && state.keyboard {
                let [x, y, w, h] = rect;
                ui.border(x, y, w, h, 8.0, u32::MAX);
            }
            let ink = if i == 3 && track.is_some_and(|track| track.repeat_one) {
                artwork.accent
            } else if enabled && i != 3 {
                u32::MAX
            } else {
                color::hex(0xffffff, if enabled { 102 } else { 72 })
            };
            media_icon(
                &mut ui,
                rect,
                i,
                playing,
                color::with_alpha(ink, alpha),
                !layout.stacked,
            );
        }

        let [rx, ry, rw, rh] = layout.rail;
        if duration > 0 && rw >= 16.0 {
            let time = time_label(current);
            let remaining = format!("-{}", time_label(duration.saturating_sub(current)));
            let time_size = if layout.stacked { 11.0 } else { 9.0 };
            let time_line = if layout.stacked { 14.0 } else { 11.0 };
            let text_y = ry + (rh - time_line) / 2.0;
            let time_ink = color::with_alpha(color::hex(0xffffff, 140), alpha);
            let inset = if layout.stacked { 26.0 } else { 10.0 };
            ui.text_line(
                Face::Mono,
                time_size,
                time_line,
                layout.card[0] + inset,
                text_y,
                time_ink,
                &time,
            );
            let remaining_x = layout.card[0] + layout.card[2]
                - inset
                - ui.measure(Face::Mono, time_size, &remaining);
            ui.text_line(
                Face::Mono,
                time_size,
                time_line,
                remaining_x,
                text_y,
                time_ink,
                &remaining,
            );
            let fraction = (current as f64 / duration as f64).clamp(0.0, 1.0) as f32;
            let target = layout.to_gui(layout.seek_target());
            let kind = widgets::Kind::Slider {
                value: fraction,
                track: [rx * layout.gui_per_dp, rw * layout.gui_per_dp],
            };
            let can_seek = controls_visible && track.is_some_and(|track| track.can_seek);
            if controls_visible {
                widgets::record_as(&lang::get("atlas.esc_music.seek"), target, can_seek, kind);
            }
            if can_seek {
                widgets::target_as(target, kind);
            }
            let hot = can_seek
                && (contains(layout.seek_target(), cursor) || state.seek_fraction.is_some());
            let focused = can_seek && self.pause_focus == Some(SEEK_ID);
            widgets::slider_cursor(hot, true, state.seek_fraction.is_some());
            let hover_step = elapsed / 0.2;
            state.seek_hover = if hot {
                (state.seek_hover + hover_step).min(1.0)
            } else {
                (state.seek_hover - hover_step).max(0.0)
            };
            let rail_h = if layout.stacked {
                5.0 + 3.0 * bezier(CSS_EASE, state.seek_hover)
            } else {
                3.0
            };
            let rail_y = ry + (rh - rail_h) / 2.0;
            ui.rounded(
                rx,
                rail_y,
                rw,
                rail_h,
                rail_h / 2.0,
                color::with_alpha(color::hex(0xffffff, 56), alpha),
            );
            ui.rounded(
                rx,
                rail_y,
                rw * fraction,
                rail_h,
                rail_h / 2.0,
                color::with_alpha(u32::MAX, alpha),
            );
            if focused && state.keyboard {
                ui.border(rx, ry, rw, rh, 5.0, u32::MAX);
            }
        }
        if expansion < 1.0 {
            let [x, y, w, h] = layout.to_gui(panel);
            ui.batch.clip_since(content_start, x, y, x + w, y + h);
        }
        ui.finish();
    }

    fn atlas_esc_music_layout(&self, batch: &HudBatch) -> (Layout, u64) {
        let duration = self
            .atlas_ports
            .esc_music
            .track()
            .map_or(0, |track| track.duration_ms);
        (
            Layout::new(
                batch,
                self.pause_menu_bottom((batch.width, batch.height)),
                duration,
            ),
            duration,
        )
    }

    pub(in crate::game) fn atlas_esc_music_targets(&self) -> Vec<(u8, Bounds)> {
        if !self.atlas_esc_music_visible() {
            return Vec::new();
        }
        let Some(batch) = self.gui_scale() else {
            return Vec::new();
        };
        let (layout, duration) = self.atlas_esc_music_layout(&batch);
        if !layout.visible() {
            return Vec::new();
        }
        let mut targets = vec![(
            PILL_ID,
            layout.to_gui(layout.panel(self.atlas_ports.esc_music_ui.reveal.values[0])),
        )];
        if let Some(track) = self.atlas_ports.esc_music.track()
            && (self.atlas_ports.esc_music_ui.reveal.interactive()
                || self.pause_focus == Some(PILL_ID))
        {
            targets.extend(
                PLAYBACK
                    .into_iter()
                    .zip(layout.buttons)
                    .enumerate()
                    .filter(|(i, _)| *i != 3 || track.can_repeat)
                    .map(|(_, ((id, _), rect))| (id, layout.to_gui(rect))),
            );
            if track.can_seek && duration > 0 && layout.rail[2] >= 16.0 {
                targets.push((SEEK_ID, layout.to_gui(layout.seek_target())));
            }
        }
        targets
    }

    pub(in crate::game) fn atlas_esc_music_key(&mut self, key: KeyCode) -> bool {
        if !self.atlas_esc_music_visible() {
            return false;
        }
        if matches!(
            key,
            KeyCode::Tab
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::ArrowLeft
                | KeyCode::ArrowRight
        ) {
            self.atlas_ports.esc_music_ui.keyboard = true;
        }
        let Some(id) = self.pause_focus else {
            return false;
        };
        if id == PILL_ID && matches!(key, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space) {
            let state = &mut self.atlas_ports.esc_music_ui;
            state.pinned = !state.pinned;
            state.keyboard = state.pinned;
            return true;
        }
        let Some(track) = self.atlas_ports.esc_music.track() else {
            return false;
        };
        let action = match key {
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                PLAYBACK.iter().find_map(|(control, command)| {
                    (*control == id && (!matches!(command, Command::RepeatOne) || track.can_repeat))
                        .then_some(*command)
                })
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight
                if id == SEEK_ID && track.can_seek && track.duration_ms > 0 =>
            {
                let now = position(track, Instant::now());
                let ms = if key == KeyCode::ArrowLeft {
                    now.saturating_sub(5_000)
                } else {
                    now.saturating_add(5_000).min(track.duration_ms)
                };
                Some(Command::Seek(ms))
            }
            _ => None,
        };
        if let Some(command) = action {
            self.atlas_ports.esc_music.command(command);
            self.audio.play_button_click();
        }
        action.is_some()
    }

    pub(in crate::game) fn atlas_esc_music_mouse(&mut self, button: i32, pressed: bool) -> bool {
        if !self.atlas_esc_music_visible() {
            self.atlas_ports.esc_music_ui.seek_fraction = None;
            return false;
        }
        if button != 0 {
            return false;
        }
        let Some(batch) = self.gui_scale() else {
            return false;
        };
        let (layout, duration) = self.atlas_esc_music_layout(&batch);
        if !pressed {
            let Some(fraction) = self.atlas_ports.esc_music_ui.seek_fraction.take() else {
                return false;
            };
            if duration > 0 {
                self.atlas_ports
                    .esc_music
                    .command(Command::Seek(seek_position(fraction, duration)));
            }
            return true;
        }
        let state = &mut self.atlas_ports.esc_music_ui;
        let cursor = layout.cursor(self.cursor);
        if !layout.visible() || !contains(layout.panel(state.reveal.values[0]), cursor) {
            state.pinned = false;
            state.keyboard = false;
            return false;
        }
        state.keyboard = false;
        if !state.reveal.interactive() {
            state.pinned = !state.pinned;
            self.pause_focus = Some(PILL_ID);
            return true;
        }
        if let Some(track) = self.atlas_ports.esc_music.track() {
            for (rect, (id, command)) in layout.buttons.into_iter().zip(PLAYBACK) {
                if contains(rect, cursor)
                    && (!matches!(command, Command::RepeatOne) || track.can_repeat)
                {
                    self.pause_focus = Some(id);
                    self.atlas_ports.esc_music.command(command);
                    self.audio.play_button_click();
                    return true;
                }
            }
            if track.can_seek
                && duration > 0
                && layout.rail[2] >= 16.0
                && contains(layout.seek_target(), cursor)
            {
                self.pause_focus = Some(SEEK_ID);
                state.seek_fraction = Some(layout.seek_fraction(cursor.0));
                self.audio.play_button_click();
                return true;
            }
        }
        state.pinned = !state.pinned;
        true
    }

    pub(in crate::game) fn atlas_esc_music_drag(&mut self) -> bool {
        if self.drag_button != Some(MouseButton::Left) || !self.atlas_esc_music_visible() {
            self.atlas_ports.esc_music_ui.seek_fraction = None;
            return false;
        }
        let state = &self.atlas_ports.esc_music_ui;
        if state.seek_fraction.is_none() {
            return false;
        }

        let Some(batch) = self.gui_scale() else {
            return false;
        };
        let (layout, duration) = self.atlas_esc_music_layout(&batch);
        if layout.visible() && duration > 0 {
            self.atlas_ports.esc_music_ui.seek_fraction =
                Some(layout.seek_fraction(layout.cursor(self.cursor).0));
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn media_timing_interpolates_only_playing_tracks_and_clamps_to_duration() {
        let now = Instant::now();
        let mut track = Track {
            source_id: String::new(),
            title: "Test track".into(),
            artist: "Test artist".into(),
            duration_ms: 60_000,
            position_ms: 58_250,
            playing: true,
            can_seek: true,
            can_repeat: true,
            repeat_one: false,
            native_repeat: false,
            sampled_at: now - Duration::from_millis(1500),
            cover: None,
        };
        assert_eq!(position(&track, now), 59_750);
        assert_eq!(time_label(position(&track, now)), "0:59");
        assert_eq!(position(&track, now + Duration::from_secs(4)), 60_000);
        track.playing = false;
        assert_eq!(position(&track, now), 58_250);
        assert_eq!(time_label(3_661_999), "1:01:01");
        assert_eq!(seek_position(0.5, 123_456), 61_730);
        assert_eq!(seek_position(1.0, 123_456), 123_456);
    }

    #[test]
    fn overflowing_title_returns_to_start_then_holds_for_two_seconds() {
        assert_eq!(marquee_offset(-1.0, 20.0), 0.0);
        assert_eq!(marquee_offset(22.0, 1.99), 0.0);
        assert_eq!(marquee_offset(22.0, 2.5), 11.0);
        assert_eq!(marquee_offset(22.0, 3.25), 22.0);
        assert_eq!(marquee_offset(22.0, 4.0), 11.0);
        assert_eq!(marquee_offset(22.0, 4.25), 0.0);
        assert_eq!(marquee_offset(22.0, 6.24), 0.0);
        assert_eq!(marquee_offset(22.0, 6.75), 11.0);
    }

    #[test]
    fn card_uses_the_reference_reveal_curve_and_fades_each_content_group() {
        let from = [0.0; 3];
        assert_eq!(reveal_values(from, true, 0.0), from);
        assert_eq!(reveal_values(from, true, 0.1)[1..], [1.0, 0.0]);
        assert!(reveal_values(from, true, 0.4)[0] > 1.0);
        assert_eq!(reveal_values(from, true, 0.6), [1.0; 3]);
        assert_eq!(reveal_values([1.0; 3], false, 0.6), from);
        let layout = Layout::new(&HudBatch::new([1280, 720]), 180.0, 120_000);
        assert_eq!(layout.panel(0.0), layout.pill);
        assert_eq!(layout.panel(1.0), layout.card);
    }

    #[test]
    fn controls_stay_clear_of_pause_buttons_even_in_short_windows() {
        let roomy = Layout::new(&HudBatch::new([1280, 720]), 178.0, 1_230_000);
        let compact = Layout::new(&HudBatch::new([320, 240]), 217.0, 3_600_000);
        assert!(roomy.stacked);
        assert!(roomy.to_gui(roomy.card)[1] > 178.0);
        assert!(!compact.stacked);
        assert!(compact.card[1] + compact.card[3] < 40.0);
        for layout in [roomy, compact] {
            let seek = layout.seek_target();
            for [x, y, w, h] in layout.buttons {
                assert!(y + h <= seek[1] || y >= seek[1] + seek[3]);
                assert!(x >= layout.card[0] && x + w <= layout.card[0] + layout.card[2]);
            }
            assert!(seek[2] >= 16.0);
            assert_eq!(
                layout.seek_fraction(layout.rail[0] + layout.rail[2] / 2.0),
                0.5
            );
        }
    }

    #[test]
    fn panel_size_and_hit_targets_follow_the_window_at_each_gui_scale() {
        for resolution in [[1280, 720], [1920, 1080], [3840, 2160]] {
            let mut batch = HudBatch::new(resolution);
            for scale in [1.0, 2.0, 4.0] {
                batch.scale = scale;
                batch.width = resolution[0] as f32 / scale;
                batch.height = resolution[1] as f32 / scale;
                let layout = Layout::new(&batch, batch.height * 0.72, 123_456);
                let card = layout.to_gui(layout.card);
                assert!(card[2] * scale <= resolution[0] as f32 - 20.0);
                let [x, y, w, h] = layout.buttons[1];
                let [gx, gy, gw, gh] = layout.to_gui(layout.buttons[1]);
                let pointer = layout.cursor((gx + gw / 2.0, gy + gh / 2.0));
                assert!(contains([x, y, w, h], pointer));
                let centers = layout
                    .buttons
                    .map(|[x, y, w, h]| (x + w / 2.0, y + h / 2.0));
                assert!(
                    centers
                        .iter()
                        .all(|center| (center.1 - centers[0].1).abs() < 0.001)
                );
                let first_gap = centers[1].0 - centers[0].0;
                let last_gap = centers[3].0 - centers[2].0;
                assert!((first_gap - last_gap).abs() < 0.001);
            }
        }
    }
}

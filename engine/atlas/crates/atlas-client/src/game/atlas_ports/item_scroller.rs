//! Client integration for Item Scroller 0.26.5 (masa, Sakura-Ryoko).
//! Input uses the ordinary Atlas menu clicks so the server remains authoritative.
mod config;
mod moves;
mod packets;
mod recipes;
mod ui;
mod villagers;

use crate::game::{Game, Screen};
use atlas_client::{hud::HudBatch, keybinds, lang, text::Text};
use config::Config;
use moves::{Amount, Move};
use std::{collections::BTreeSet, path::Path, sync::Arc};
use winit::{
    event::{ElementState, KeyEvent, MouseButton},
    keyboard::{KeyCode, PhysicalKey},
};

pub(super) const ID: &str = "atlas-item-scroller";

#[derive(Default)]
pub(super) struct State {
    config: Config,
    pressed: Vec<String>,
    handled_buttons: BTreeSet<String>,
    drag: Option<Drag>,
    candidate: Option<(usize, Option<Arc<str>>)>,
    source: Option<usize>,
    ui: ui::State,
    recipes: recipes::State,
    clicks: packets::State,
    villagers: villagers::State,
}

struct Drag {
    binding: &'static str,
    action: Move,
    position: (f32, f32),
    last_slot: Option<usize>,
    visited: BTreeSet<usize>,
}

impl State {
    pub(super) fn load(home: &Path) -> Self {
        Self {
            config: Config::load(home),
            ..Self::default()
        }
    }

    fn save_config(&self, home: &Path) {
        if let Err(error) = self.config.save(home) {
            log::warn!("Item Scroller could not save its settings: {error}");
        }
    }

    fn held(&self, name: &str) -> bool {
        self.config.chord(name, &self.pressed, true)
    }
    fn track(&mut self, key: &str, down: bool) -> Vec<String> {
        let prior = self.pressed.clone();
        if down {
            if !self.pressed.iter().any(|pressed| pressed == key) {
                self.pressed.push(key.to_owned());
            }
        } else {
            self.pressed.retain(|pressed| pressed != key);
        }
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| !self.held(drag.binding))
        {
            self.drag = None;
        }
        prior
    }
}

const DRAGS: &[(&str, Move)] = &[
    ("keyDragMoveStacks", Move::Other(Amount::Stack)),
    ("keyDragMoveLeaveOne", Move::Other(Amount::LeaveOne)),
    ("keyDragMoveMatching", Move::Other(Amount::Matching)),
    ("keyDragMoveOne", Move::Other(Amount::One)),
    ("keyDragDropLeaveOne", Move::Drop(Amount::LeaveOne)),
    ("keyDragDropSingle", Move::Drop(Amount::One)),
    ("keyDragDropStacks", Move::Drop(Amount::Stack)),
    (
        "wsMoveDownLeaveOne",
        Move::Vertical(false, Amount::LeaveOne),
    ),
    (
        "wsMoveDownMatching",
        Move::Vertical(false, Amount::Matching),
    ),
    ("wsMoveDownSingle", Move::Vertical(false, Amount::One)),
    ("wsMoveDownStacks", Move::Vertical(false, Amount::Stack)),
    ("wsMoveUpLeaveOne", Move::Vertical(true, Amount::LeaveOne)),
    ("wsMoveUpMatching", Move::Vertical(true, Amount::Matching)),
    ("wsMoveUpSingle", Move::Vertical(true, Amount::One)),
    ("wsMoveUpStacks", Move::Vertical(true, Amount::Stack)),
];

fn key_name(key: KeyCode) -> Option<String> {
    let key = keybinds::key_name(key)?.strip_prefix("key.keyboard.")?;
    if let Some(num) = key.strip_prefix("keypad.") {
        return Some(format!("KP_{}", num.replace('.', "_").to_ascii_uppercase()));
    }
    Some(key.replace('.', "_").to_ascii_uppercase())
}

fn mouse_name(button: MouseButton) -> String {
    let index = match button {
        MouseButton::Left => 1,
        MouseButton::Right => 2,
        MouseButton::Middle => 3,
        MouseButton::Back => 4,
        MouseButton::Forward => 5,
        MouseButton::Other(index) => u32::from(index) + 1,
    };
    format!("BUTTON_{index}")
}

impl Game<'_> {
    fn item_scroller_enabled(&self) -> bool {
        self.atlas_port_on(ID)
            && self
                .atlas_ports
                .item_scroller
                .config
                .general("modMainToggle")
    }

    fn item_scroller_gui(&self) -> bool {
        matches!(self.screen, Screen::Inventory | Screen::Creative)
            && !self.dialog_open()
            && !self.native_screen_shown()
            && !self
                .atlas_ports
                .item_scroller
                .config
                .blacklisted("guiBlacklist", &self.item_scroller_gui_aliases())
    }

    pub(in crate::game) fn atlas_item_scroller_key(&mut self, event: &KeyEvent) -> bool {
        if !self.atlas_port_on(ID) {
            return false;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        let pressed = event.state == ElementState::Pressed;
        let prior = key_name(code).map(|key| self.atlas_ports.item_scroller.track(&key, pressed));
        if self.native_mod_screen() == Some(ID) {
            return self.item_scroller_config_key(code, pressed, event.text.as_deref(), self.edit_shortcut(event));
        }
        if event.repeat || self.prompt_open() || self.sign_edit.is_some() || self.book.is_some() {
            return false;
        }
        if pressed && self.item_scroller_recipe_view() && self.item_scroller_select_key(code) {
            return true;
        }
        prior.is_some_and(|prior| self.item_scroller_hotkey(&prior))
    }

    pub(in crate::game) fn atlas_item_scroller_mouse(
        &mut self,
        button: MouseButton,
        pressed: bool,
    ) -> bool {
        if !self.atlas_port_on(ID) {
            return false;
        }
        let name = mouse_name(button);
        let prior = self.atlas_ports.item_scroller.track(&name, pressed);
        let config = self.native_mod_screen() == Some(ID);
        if !pressed && self.atlas_ports.item_scroller.handled_buttons.remove(&name) {
            if config {
                self.item_scroller_config_mouse(button, false);
            }
            return true;
        }
        if config {
            return self.item_scroller_config_mouse(button, pressed);
        }
        if self.prompt_open() || self.sign_edit.is_some() || self.book.is_some() {
            return false;
        }
        let handled = self.item_scroller_hotkey(&prior)
            || (pressed
                && self.item_scroller_enabled()
                && self.item_scroller_gui()
                && self.screen == Screen::Inventory
                && self.item_scroller_click(button));
        if pressed && handled {
            self.atlas_ports.item_scroller.handled_buttons.insert(name);
            self.inv_clicks.skip_release();
        }
        handled
    }

    fn item_scroller_hotkey(&mut self, prior: &[String]) -> bool {
        let gui = self.screen != Screen::Playing;
        let fired = |game: &Self, name| {
            let state = &game.atlas_ports.item_scroller;
            state.config.fires(name, prior, &state.pressed, gui)
        };
        if fired(self, "openConfigGui")
            && self.screen != Screen::Chat
            && !self.recipe_search_focused()
        {
            return self.atlas_item_scroller_open();
        }
        if fired(self, "toggleModOnOff") {
            let state = &mut self.atlas_ports.item_scroller;
            let enabled = state.config.toggle_enabled();
            state.save_config(&Self::game_dir());
            self.send_overlay_message(Text::tr(
                if enabled {
                    "itemscroller.message.toggled_mod_on"
                } else {
                    "itemscroller.message.toggled_mod_off"
                },
                &[],
            ));
            return true;
        }
        if !self.item_scroller_enabled()
            || !self.item_scroller_gui()
            || self.recipe_search_focused()
        {
            return false;
        }
        let slot = self.inventory_target().0;
        if let Some(&(binding, action)) = DRAGS.iter().find(|(name, _)| fired(self, name))
            && self.carried.is_none()
            && (slot.is_some() || matches!(action, Move::Other(Amount::Stack)))
        {
            let should_cancel = slot.is_some_and(|slot| self.item_scroller_drag_step(slot, action));
            self.atlas_ports.item_scroller.drag = Some(Drag {
                binding,
                action,
                position: self.cursor,
                last_slot: slot,
                visited: slot.into_iter().collect(),
            });
            return slot.is_some() && (self.screen != Screen::Creative || should_cancel);
        }
        if let Some(slot) = slot {
            if fired(self, "keyMoveEverything") {
                self.item_scroller_move_stacks(slot, false, true, false);
                return true;
            }
            if fired(self, "dropAllMatching")
                && self
                    .atlas_ports
                    .item_scroller
                    .config
                    .toggle("enableDropkeyDropMatching")
                && let Some(stack) = self.slot_view(slot)
            {
                self.item_scroller_drop_matching(slot, &stack);
                return true;
            }
        }
        if fired(self, "sortInventory")
            && self
                .atlas_ports
                .item_scroller
                .config
                .general("sortInventoryToggle")
        {
            self.item_scroller_sort(slot);
            return true;
        }
        if fired(self, "slotDebug") {
            log::info!(
                "Item Scroller: screen={}, slot={slot:?}, menu={:?}",
                self.screen.id(),
                self.remote_menu_type()
            );
            return true;
        }
        for name in [
            "craftEverything",
            "moveCraftResults",
            "throwCraftResults",
            "massCraftToggle",
            "storeRecipe",
        ] {
            if fired(self, name) && self.item_scroller_recipe_hotkey(name, slot) {
                return true;
            }
        }
        fired(self, "villagerTradeFavorites") && self.item_scroller_trade_favorites()
    }

    fn item_scroller_click(&mut self, button: MouseButton) -> bool {
        if self.item_scroller_recipe_click(button) || self.item_scroller_trade_click(button) {
            return true;
        }
        let (slot, outside) = self.inventory_target();
        if let Some(carried) = &self.carried
            && let Some((src, before)) = &self.atlas_ports.item_scroller.candidate
            && before.as_ref() != Some(&carried.item)
        {
            self.atlas_ports.item_scroller.source = Some(*src);
        }
        if !matches!(button, MouseButton::Left | MouseButton::Right) {
            return false;
        }
        if let Some(slot) = slot {
            self.atlas_ports.item_scroller.candidate =
                Some((slot, self.carried.as_ref().map(|item| item.item.clone())));
        }
        use atlas_client::menu::Input;
        if button == MouseButton::Right
            && slot == Some(200)
            && self
                .atlas_ports
                .item_scroller
                .config
                .toggle("enableRightClickCraftingOneStack")
        {
            return self.item_scroller_right_click_craft();
        }
        if button != MouseButton::Left || !self.has_shift_down() {
            return false;
        }
        let state = &self.atlas_ports.item_scroller;
        let place = state.config.toggle("enableShiftPlaceItems");
        let drop = state.config.toggle("enableShiftDropItems");
        let source = state.source;
        if place
            && let Some(stack) = self.carried.clone()
            && let Some(slot) = slot
            && self.slot_view(slot).is_none()
            && self.item_scroller_room(slot, &stack)
        {
            self.item_scroller_click_slot(Some(slot), 0, Input::Pickup);
            self.item_scroller_move_stacks(slot, true, false, false);
            return true;
        }
        if drop
            && outside
            && let Some(stack) = self.carried.clone()
            && let Some(source) = source
        {
            self.item_scroller_click_slot(None, 0, Input::Pickup);
            self.item_scroller_drop_matching(source, &stack);
            return true;
        }
        false
    }

    pub(in crate::game) fn atlas_item_scroller_drag(&mut self) -> bool {
        if !self.item_scroller_enabled() || !self.item_scroller_gui() || self.carried.is_some() {
            self.atlas_ports.item_scroller.drag = None;
            return false;
        }
        let Some(mut drag) = self.atlas_ports.item_scroller.drag.take() else {
            return false;
        };
        let endpoint = self.cursor;
        let Some(r) = &self.renderer else {
            return false;
        };
        let batch = HudBatch::new([r.config.width, r.config.height]);
        let (dx, dy) = (endpoint.0 - drag.position.0, endpoint.1 - drag.position.1);
        let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 8192.0) as usize;
        let once_per_gesture = drag.action.once()
            || (self.screen == Screen::Creative && !matches!(drag.action, Move::Other(Amount::Stack)));
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let slot = self.slot_at(&batch, drag.position.0 + dx * t, drag.position.1 + dy * t);
            if let Some(slot) = slot.filter(|&slot| Some(slot) != drag.last_slot)
                && (!once_per_gesture || drag.visited.insert(slot))
            {
                self.item_scroller_drag_step(slot, drag.action);
            }
            drag.last_slot = slot;
        }
        drag.position = endpoint;
        self.atlas_ports.item_scroller.drag = Some(drag);
        true
    }

    pub(in crate::game) fn atlas_item_scroller_scroll(&mut self, amount: f64) -> bool {
        if self.native_mod_screen() == Some(ID) {
            self.item_scroller_config_scroll(amount);
            return true;
        }
        if !self.item_scroller_enabled()
            || !self.item_scroller_gui()
            || self.screen != Screen::Inventory
            || amount == 0.0
        {
            return false;
        }
        if self.item_scroller_recipe_view() {
            self.item_scroller_scroll_recipe(amount < 0.0);
            return true;
        }
        if self.carried.is_some() {
            return false;
        }
        let Some(slot) = self
            .inventory_target()
            .0
            .filter(|&slot| !self.item_scroller_slot_blacklisted(slot))
        else {
            return false;
        };
        let state = &self.atlas_ports.item_scroller;
        let mode = moves::wheel_mode(
            state.held("modifierMoveEverything"),
            state.held("modifierMoveMatching"),
            state.held("modifierMoveStack"),
        );
        let mut out = amount > 0.0;
        if state.config.general("useSlotPositionAwareScrollDirection") {
            let at = self.slot_position(slot).1;
            let above = self.slots().into_iter().any(|other| {
                !moves::same_inventory(other, slot, false) && self.slot_position(other).1 < at
            });
            out = out == above;
        }
        let settings = &self.atlas_ports.item_scroller.config;
        if settings.general(if mode == Amount::One {
            "reverseScrollDirectionSingle"
        } else {
            "reverseScrollDirectionStacks"
        }) {
            out = !out;
        }
        if slot == 200 && settings.toggle("enableCraftingFeatures") {
            return self.item_scroller_craft_wheel(out, mode);
        }
        if settings.toggle("enableScrollingVillager") && self.item_scroller_merchant_result(slot) {
            return self.item_scroller_trade_wheel(out, mode == Amount::Stack);
        }
        let toggle = match mode {
            Amount::One => "enableScrollingSingle",
            Amount::Stack => "enableScrollingStacks",
            Amount::Matching => "enableScrollingMatchingStacks",
            Amount::Everything => "enableScrollingEverything",
            Amount::LeaveOne => return false,
        };
        if !settings.toggle(toggle) || self.slot_view(slot).is_none() {
            return false;
        }
        match mode {
            Amount::One if out => {
                self.item_scroller_one_out(slot);
            }
            Amount::One => {
                self.item_scroller_one_in(slot);
            }
            _ => self.item_scroller_move_stacks(
                slot,
                mode != Amount::Everything,
                out,
                mode == Amount::Stack,
            ),
        }
        true
    }

    pub(in crate::game) fn atlas_item_scroller_tick(&mut self) {
        self.item_scroller_flush_clicks();
        if !self.atlas_port_on(ID) {
            return;
        }
        if !self.focused {
            let state = &mut self.atlas_ports.item_scroller;
            state.pressed.clear();
            state.handled_buttons.clear();
            state.drag = None;
        }
        if !self.item_scroller_enabled() || !self.item_scroller_gui() {
            let state = &mut self.atlas_ports.item_scroller;
            state.drag = None;
            state.source = None;
            state.candidate = None;
        }
        self.item_scroller_recipe_tick();
        self.item_scroller_trade_tick();
    }

    pub(in crate::game) fn atlas_item_scroller_render(&mut self, batch: &mut HudBatch) -> bool {
        if self.native_mod_screen() == Some(ID) {
            self.item_scroller_render_config(batch);
            return true;
        }
        if self.item_scroller_enabled() && self.item_scroller_gui() {
            self.item_scroller_render_recipes(batch);
            self.item_scroller_render_trades(batch);
            self.item_scroller_render_clicks(batch);
        }
        false
    }

    fn item_scroller_gui_aliases(&self) -> [&'static str; 3] {
        let (mapped, intermediary, mojang) = if self.screen == Screen::Creative {
            (
                "CreativeInventoryScreen",
                "net.minecraft.class_481",
                "CreativeModeInventoryScreen",
            )
        } else if self
            .station
            .as_ref()
            .is_some_and(|s| s.kind == crate::game::stations::Kind::Merchant)
        {
            (
                "MerchantScreen",
                "net.minecraft.class_492",
                "MerchantScreen",
            )
        } else if self.craft_size == 3 && self.container.is_none() && self.station.is_none() {
            (
                "CraftingScreen",
                "net.minecraft.class_479",
                "CraftingScreen",
            )
        } else if self
            .remote_menu_type()
            .is_some_and(|m| m.starts_with("minecraft:generic_9x"))
            || self.chest_rows().is_some()
        {
            (
                "GenericContainerScreen",
                "net.minecraft.class_476",
                "ContainerScreen",
            )
        } else {
            (
                "InventoryScreen",
                "net.minecraft.class_490",
                "InventoryScreen",
            )
        };
        [mapped, intermediary, mojang]
    }

    fn item_scroller_slot_blacklisted(&self, slot: usize) -> bool {
        let aliases = if slot == 200 {
            [
                "CraftingResultSlot",
                "ResultSlot",
                "net.minecraft.class_1734",
            ]
        } else if self.item_scroller_merchant_result(slot) {
            [
                "TradeOutputSlot",
                "MerchantResultSlot",
                "net.minecraft.class_1727",
            ]
        } else {
            [
                "Slot",
                "net.minecraft.screen.slot.Slot",
                "net.minecraft.class_1735",
            ]
        };
        self.atlas_ports
            .item_scroller
            .config
            .blacklisted("slotBlacklist", &aliases)
    }
}

fn label(key: &str) -> String {
    lang::get(&format!("itemscroller.{key}"))
}

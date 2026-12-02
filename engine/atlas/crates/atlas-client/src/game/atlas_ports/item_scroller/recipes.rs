//! Item Scroller's saved crafting patterns, mass craft shortcuts and recipe overlay.
use super::{Game, Screen, key_name, moves::Amount};
use atlas_client::{
    hud::{HudBatch, rgba},
    items::ItemStack,
    lang,
    menu::Input,
    text::Text,
    ui,
};
use atlas_items::item_nbt::{item_from_nbt, item_to_nbt};
use atlas_world::nbt::{self, Limits, NamedTag, Tag};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use winit::{event::MouseButton, keyboard::KeyCode};

const PAGE: usize = 18;
const TOTAL: usize = 144;

#[derive(Clone)]
struct Recipe {
    ingredients: Vec<Option<ItemStack>>,
    result: ItemStack,
}

pub(super) struct State {
    recipes: Vec<Option<Recipe>>,
    selected: usize,
    file: Option<PathBuf>,
    ticker: u64,
    book_cooldown: u8,
}

impl Default for State {
    fn default() -> Self {
        Self {
            recipes: vec![None; TOTAL],
            selected: 0,
            file: None,
            ticker: 0,
            book_cooldown: 0,
        }
    }
}

fn number(tag: Option<&Tag>) -> Option<usize> {
    match tag? {
        Tag::Byte(n) => Some(*n as u8 as usize),
        Tag::Short(n) => usize::try_from(*n).ok(),
        Tag::Int(n) => usize::try_from(*n).ok(),
        _ => None,
    }
}

impl State {
    fn load(&mut self, file: &Path) -> io::Result<()> {
        let root = read_storage(file)?;
        self.selected = number(root.get("Selected"))
            .filter(|&i| i < TOTAL)
            .unwrap_or(0);
        if let Some(Tag::List(recipes)) = root.get("Recipes") {
            for entry in recipes {
                let Some(index) = number(entry.get("RecipeIndex")).filter(|&i| i < TOTAL) else {
                    continue;
                };
                let Some(length) = number(entry.get("Length")).filter(|&n| n == 4 || n == 9) else {
                    continue;
                };
                let Some(result) = entry.get("Result").and_then(item_from_nbt) else {
                    continue;
                };
                let mut ingredients = vec![None; length];
                if let Some(Tag::List(items)) = entry.get("Ingredients") {
                    for item in items {
                        if let Some(slot) =
                            number(item.get("Slot")).and_then(|i| ingredients.get_mut(i))
                        {
                            *slot = item_from_nbt(item);
                        }
                    }
                }
                self.recipes[index] = Some(Recipe {
                    ingredients,
                    result,
                });
            }
        }
        Ok(())
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let entries = self
            .recipes
            .iter()
            .enumerate()
            .filter_map(|(i, recipe)| {
                let recipe = recipe.as_ref()?;
                let ingredients = recipe
                    .ingredients
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, item)| {
                        let Tag::Compound(mut item) = item_to_nbt(item.as_ref()?) else {
                            return None;
                        };
                        item.insert("Slot".into(), Tag::Int(slot as i32));
                        Some(Tag::Compound(item))
                    })
                    .collect();
                Some(Tag::compound([
                    ("Length", Tag::Int(recipe.ingredients.len() as i32)),
                    ("Result", item_to_nbt(&recipe.result)),
                    ("Ingredients", Tag::List(ingredients)),
                    ("RecipeIndex", Tag::Byte(i as i8)),
                ]))
            })
            .collect();
        write_storage(
            file,
            Tag::compound([
                ("Recipes", Tag::List(entries)),
                ("Selected", Tag::Byte(self.selected as i8)),
            ]),
        )
    }

    fn persist(&self) {
        if let Err(error) = self.save() {
            log::warn!("Item Scroller could not save crafting recipes: {error}");
        }
    }

    fn selected(&self) -> Option<Recipe> {
        self.recipes[self.selected].clone()
    }

    fn select(&mut self, index: isize) {
        if let Ok(index) = usize::try_from(index)
            && index < TOTAL
            && index != self.selected
        {
            self.selected = index;
            self.persist();
        }
    }
}

pub(super) fn read_storage(file: &Path) -> io::Result<Tag> {
    const MAX_NBT: u64 = 4 * 1024 * 1024;
    let mut bytes = Vec::new();
    GzDecoder::new(fs::File::open(file)?)
        .take(MAX_NBT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_NBT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Item Scroller data file too large",
        ));
    }
    let (root, _) = nbt::read_named(&bytes, Limits::saved()).map_err(io::Error::other)?;
    Ok(root.tag)
}

pub(super) fn write_storage(file: &Path, tag: Tag) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let root = NamedTag {
        name: "".into(),
        tag,
    };
    let bytes = nbt::write_named(&root, Limits::saved()).map_err(io::Error::other)?;
    let pending = file.with_extension("nbt.tmp");
    let mut output = GzEncoder::new(fs::File::create(&pending)?, Compression::default());
    output.write_all(&bytes)?;
    output.finish()?;
    fs::rename(&pending, file)
}

pub(super) fn world_key(game: &Game<'_>) -> Option<String> {
    game.integrated
        .as_ref()
        .map(|s| s.world_name.clone())
        .or_else(|| game.remote.as_ref().map(|r| r.session.address.clone()))
        .filter(|name| !name.is_empty())
        .map(|name| {
            name.chars()
                .take(160)
                .map(|c| {
                    if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                        c
                    } else {
                        '_'
                    }
                })
                .collect()
        })
}

struct Layout {
    x: f32,
    y: f32,
    scale: f32,
}

impl Layout {
    fn new(usable: f32, height: f32) -> Option<Self> {
        let size = (height / 10.2 * (16.0 / 18.0))
            .floor()
            .min(((usable - 32.0) / 5.8 * (16.0 / 18.0)).floor());
        if size <= 0.0 {
            return None;
        }
        let scale = size / 16.0;
        Some(Self {
            x: usable - (66.0 * scale).floor(),
            y: (18.0 * scale).floor(),
            scale,
        })
    }
    fn pos(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.x + (x * self.scale).trunc(),
            self.y + (y * self.scale).trunc(),
        )
    }
    fn entry(&self, index: usize) -> (f32, f32) {
        self.pos((16 + (index / 9) * 32) as f32, ((index % 9) * 18) as f32)
    }
    fn ingredient(&self, index: usize, width: usize) -> (f32, f32) {
        self.pos(
            -49.0 + ((index % width) * 17) as f32,
            54.0 + ((index / width) * 17) as f32,
        )
    }
    fn contains(&self, point: (f32, f32), (x, y): (f32, f32)) -> bool {
        let size = (16.0 * self.scale).floor();
        point.0 >= x && point.0 <= x + size && point.1 >= y && point.1 <= y + size
    }
}

impl Game<'_> {
    fn item_scroller_crafting(&self) -> bool {
        self.screen == Screen::Inventory && self.slots().contains(&200)
    }

    pub(super) fn item_scroller_recipe_view(&self) -> bool {
        self.item_scroller_enabled()
            && self.item_scroller_crafting()
            && self.atlas_ports.item_scroller.held("recipeView")
    }

    fn item_scroller_recipe_layout(&self, batch: &HudBatch) -> Option<Layout> {
        Layout::new(self.inventory_origin(batch).0, batch.height)
    }

    fn item_scroller_recipe_at(&self) -> Option<usize> {
        if !self.item_scroller_recipe_view() {
            return None;
        }
        let r = self.renderer.as_ref()?;
        let batch = HudBatch::new([r.config.width, r.config.height]);
        let layout = self.item_scroller_recipe_layout(&batch)?;
        let first = self.atlas_ports.item_scroller.recipes.selected / PAGE * PAGE;
        (0..PAGE)
            .find(|&i| layout.contains(self.cursor, layout.entry(i)))
            .map(|i| first + i)
    }

    pub(super) fn item_scroller_select_key(&mut self, key: KeyCode) -> bool {
        let selected = self.atlas_ports.item_scroller.recipes.selected as isize;
        let change = if self.has_shift_down() {
            PAGE as isize
        } else {
            (PAGE / 2) as isize
        };
        let index = match key {
            KeyCode::ArrowUp => selected - 1,
            KeyCode::ArrowDown => selected + 1,
            KeyCode::ArrowLeft => selected - change,
            KeyCode::ArrowRight => selected + change,
            _ => crate::game::HOTBAR_DIGITS
                .iter()
                .position(|k| *k == key)
                .map_or(-1, |i| i as isize),
        };
        if (0..TOTAL as isize).contains(&index) {
            self.atlas_ports.item_scroller.recipes.select(index);
            return true;
        }
        false
    }

    pub(super) fn item_scroller_scroll_recipe(&mut self, forward: bool) {
        let state = &mut self.atlas_ports.item_scroller.recipes;
        state.select(state.selected as isize + if forward { 1 } else { -1 });
    }

    pub(super) fn item_scroller_render_recipes(&mut self, batch: &mut HudBatch) {
        if !self.item_scroller_recipe_view() {
            return;
        }
        let Some(layout) = self.item_scroller_recipe_layout(batch) else {
            return;
        };
        let state = &self.atlas_ports.item_scroller;
        let index = state.recipes.selected;
        let page = index / PAGE;
        let hovered = (0..PAGE)
            .find(|&i| layout.contains(self.cursor, layout.entry(i)))
            .map(|i| page * PAGE + i);
        let mut tooltip =
            hovered.and_then(|i| state.recipes.recipes[i].as_ref().map(|r| r.result.clone()));
        let label = lang::get("itemscroller.gui.label.recipe_page");
        let label = label.replacen("%d", &(page + 1).to_string(), 1).replacen(
            "%d",
            &(TOTAL / PAGE).to_string(),
            1,
        );
        let (x, y) = layout.pos(16.0, -12.0);
        ui::text_scaled(
            batch,
            &self.gui.atlas,
            &Text::literal(label),
            x,
            y,
            layout.scale,
            rgba(192, 192, 192, 192),
        );
        for i in 0..PAGE {
            let id = page * PAGE + i;
            let (x, y) = layout.entry(i);
            let recipe = state.recipes.recipes[id].as_ref();
            self.item_scroller_recipe_slot(
                batch,
                recipe.map(|r| &r.result),
                x,
                y,
                layout.scale,
                id == index,
            );
            let num = (id + 1).to_string();
            let width = HudBatch::text_width(&self.gui.atlas, &num) * 0.75;
            ui::text_scaled(
                batch,
                &self.gui.atlas,
                &Text::literal(num),
                x - ((width.floor() + 2.0) * layout.scale).floor(),
                y + (5.0 * layout.scale).floor(),
                layout.scale * 0.75,
                rgba(192, 192, 192, 255),
            );
        }
        if state.config.general("craftingRenderRecipeItems")
            && let Some(recipe) = &state.recipes.recipes[hovered.unwrap_or(index)]
        {
            let n = if recipe.ingredients.len() > 4 { 3 } else { 2 };
            for (i, ingredient) in recipe.ingredients.iter().enumerate() {
                let (x, y) = layout.ingredient(i, n);
                self.item_scroller_recipe_slot(
                    batch,
                    ingredient.as_ref(),
                    x,
                    y,
                    layout.scale,
                    false,
                );
                if tooltip.is_none() && layout.contains(self.cursor, (x, y)) {
                    tooltip = ingredient.clone();
                }
            }
        }
        if let Some(stack) = tooltip {
            self.draw_stack_tooltip(batch, &stack, self.cursor.0, self.cursor.1);
        }
    }

    fn item_scroller_recipe_slot(
        &self,
        batch: &mut HudBatch,
        item: Option<&ItemStack>,
        x: f32,
        y: f32,
        scale: f32,
        focused: bool,
    ) {
        let atlas = &self.gui.atlas;
        let size = (16.0 * scale).floor();
        if focused {
            batch.fill(atlas, x - 1.0, y - 1.0, size + 2.0, 1.0, u32::MAX);
            batch.fill(atlas, x - 1.0, y + size, size + 2.0, 1.0, u32::MAX);
            batch.fill(atlas, x - 1.0, y, 1.0, size, u32::MAX);
            batch.fill(atlas, x + size, y, 1.0, size, u32::MAX);
        }
        batch.fill(atlas, x, y, size, size, rgba(255, 255, 255, 32));
        if let Some(item) = item {
            let mut item = item.clone();
            item.count = 1;
            let start = batch.vertices.len();
            self.draw_item(batch, &item, x, y);
            batch.scale_since(start, x, y, scale, scale);
        }
    }

    pub(super) fn item_scroller_recipe_click(&mut self, button: MouseButton) -> bool {
        let Some(index) = self.item_scroller_recipe_at() else {
            return false;
        };
        let vanilla = atlas_client::keybinds::mouse_name(button);
        let pick = self.settings.keys.get("key.pickItem") == vanilla;
        let attack = self.settings.keys.get("key.attack") == vanilla;
        let use_key = self.settings.keys.get("key.use") == vanilla;
        if pick {
            self.item_scroller_clear_grid(None, false);
            return true;
        }
        if !attack && !use_key {
            return false;
        }
        let selected = self.atlas_ports.item_scroller.recipes.selected;
        let changed = selected != index;
        self.atlas_ports
            .item_scroller
            .recipes
            .select(index as isize);
        let current = self.atlas_ports.item_scroller.recipes.selected();
        let shift = self.has_shift_down();
        if changed {
            self.item_scroller_clear_grid(None, false);
        } else if let Some(recipe) = current {
            self.item_scroller_fill_grid(&recipe, shift, false);
        }
        if use_key {
            let drop = atlas_client::keybinds::key_code(self.settings.keys.get("key.drop"))
                .and_then(key_name)
                .is_some_and(|key| self.atlas_ports.item_scroller.pressed.contains(&key));
            if drop && shift {
                let carpet = self
                    .atlas_ports
                    .item_scroller
                    .config
                    .general("carpetCtrlQCraftingEnabledOnServer");
                self.item_scroller_drop_crafts(if carpet { 1 } else { 1024 });
            } else if drop {
                self.item_scroller_click_slot(Some(200), 0, Input::Throw);
            } else if shift {
                self.item_scroller_quick(200);
            } else {
                self.item_scroller_take_result(200);
            }
        }
        true
    }

    pub(super) fn item_scroller_recipe_hotkey(&mut self, name: &str, slot: Option<usize>) -> bool {
        if name == "massCraftToggle" {
            let state = &mut self.atlas_ports.item_scroller;
            let tab = super::config::Tab::Generic;
            if let Some(spec) = tab
                .options()
                .iter()
                .copied()
                .find(|row| row.0 == "massCraftHold")
            {
                let hold = !state.config.general("massCraftHold");
                state.config.set(tab, spec, &serde_json::json!(hold));
                state.save_config(&Self::game_dir());
            }
            return true;
        }
        if name == "storeRecipe" {
            if !self.item_scroller_recipe_view() || slot != Some(200) {
                return false;
            }
            let recipe = self.craft_result().map(|result| Recipe {
                ingredients: self.craft_grid[..self.craft_size * self.craft_size].to_vec(),
                result,
            });
            let state = &mut self.atlas_ports.item_scroller.recipes;
            state.recipes[state.selected] = recipe;
            state.persist();
            return true;
        }
        if let Some(recipe) = self.atlas_ports.item_scroller.recipes.selected() {
            match name {
                "craftEverything" if self.item_scroller_crafting() => {
                    if self.item_scroller_clear_grid(None, false) {
                        self.item_scroller_fill_grid(&recipe, true, false);
                        self.item_scroller_craft_all(&recipe);
                    }
                }
                "throwCraftResults" if self.item_scroller_crafting() => {
                    self.item_scroller_throw_craft_results(&recipe)
                }
                "moveCraftResults" => {
                    let slots = self.item_scroller_slots();
                    if let Some(reference) = slots.iter().copied().find(|&i| {
                        self.slot_view(i)
                            .is_some_and(|s| s.same_item_same_components(&recipe.result))
                            && slots.iter().copied().any(|other| {
                                !super::moves::same_inventory(i, other, false)
                                    && self.slot_position(other).1 < self.slot_position(i).1
                            })
                    }) {
                        self.item_scroller_move_stacks(reference, true, true, false);
                    }
                }
                _ => {}
            }
        }
        true
    }

    pub(super) fn item_scroller_craft_wheel(&mut self, out: bool, amount: Amount) -> bool {
        let recipe = self.atlas_ports.item_scroller.recipes.selected();
        if out {
            if let Some(result) = self.craft_result() {
                if let Some(recipe) = recipe
                    && result.same_item_same_components(&recipe.result)
                {
                    match amount {
                        Amount::Everything => self.item_scroller_craft_all(&recipe),
                        Amount::Stack => {
                            self.item_scroller_quick(200);
                        }
                        _ => {
                            self.item_scroller_take_result(200);
                        }
                    }
                }
            } else {
                self.item_scroller_clear_grid(None, false);
            }
        } else if let Some(recipe) = recipe {
            self.item_scroller_fill_grid(&recipe, amount == Amount::Stack, false);
        }
        true
    }

    pub(super) fn item_scroller_take_result(&mut self, slot: usize) -> bool {
        if self.carried.is_some() {
            return false;
        }
        let Some(result) = self.slot_view(slot) else {
            return false;
        };
        self.item_scroller_pick(slot, false);
        if self.carried.is_none() {
            return false;
        }
        let slots = self.item_scroller_slots();
        for id in slots.iter().copied().rev().filter(|&id| id < 36) {
            if self.slot_view(id).is_some() && self.item_scroller_room(id, &result) {
                self.item_scroller_pick(id, false);
                if self.carried.is_none() {
                    return true;
                }
            }
        }
        for id in slots.into_iter().filter(|&id| id < 36) {
            if self.slot_view(id).is_none() && self.item_scroller_room(id, &result) {
                self.item_scroller_pick(id, false);
                if self.carried.is_none() {
                    return true;
                }
            }
        }
        true
    }

    pub(super) fn item_scroller_right_click_craft(&mut self) -> bool {
        let Some(result) = self.craft_result() else {
            return false;
        };
        if self
            .carried
            .as_ref()
            .is_some_and(|stack| !stack.same_item_same_components(&result))
        {
            return false;
        }
        let mut previous = self.carried.as_ref().map_or(0, |stack| stack.count);
        for _ in 0..self.max_stack(&result) {
            self.item_scroller_pick(200, true);
            let Some(held) = self.carried.as_ref() else {
                break;
            };
            if held.count <= previous
                || held.count >= self.max_stack(held)
                || self
                    .craft_result()
                    .is_none_or(|out| !out.same_item_same_components(held))
            {
                break;
            }
            previous = held.count;
        }
        true
    }

    fn item_scroller_clear_grid(&mut self, recipe: Option<&Recipe>, drop: bool) -> bool {
        if !self.item_scroller_crafting() || self.carried.is_some() {
            return false;
        }
        let mut cleared = true;
        for i in 0..self.craft_size * self.craft_size {
            let slot = i + 100;
            if let Some(stack) = self.slot_view(slot)
                && recipe
                    .and_then(|p| p.ingredients.get(i)?.as_ref())
                    .is_none_or(|ingredient| !stack.same_item_same_components(ingredient))
            {
                self.item_scroller_quick(slot);
                if drop && self.slot_view(slot).is_some() {
                    self.item_scroller_drop_everywhere(&stack);
                }
                cleared &= self.slot_view(slot).is_none();
            }
        }
        cleared
    }

    fn item_scroller_fill_grid(&mut self, recipe: &Recipe, fill: bool, swaps: bool) -> bool {
        if !self.item_scroller_crafting()
            || recipe.ingredients.len() > self.craft_size * self.craft_size
            || !self.item_scroller_clear_grid(Some(recipe), false)
        {
            return false;
        }
        let inventory: Vec<_> = self
            .item_scroller_slots()
            .into_iter()
            .filter(|&s| s < 36)
            .collect();
        let mut groups: Vec<(&ItemStack, Vec<usize>)> = Vec::new();
        for (i, ingredient) in recipe
            .ingredients
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, s.as_ref()?)))
        {
            if let Some((_, ids)) = groups
                .iter_mut()
                .find(|(stack, _)| stack.same_item_same_components(ingredient))
            {
                ids.push(100 + i);
            } else {
                groups.push((ingredient, vec![100 + i]));
            }
        }
        let mut changed = false;
        for (stack, targets) in groups {
            if swaps {
                for target in targets {
                    if self
                        .slot_view(target)
                        .as_ref()
                        .is_some_and(|held| held.same_item_same_components(stack))
                    {
                        continue;
                    }
                    if let Some(source) = inventory.iter().copied().find(|&source| {
                        self.slot_view(source)
                            .is_some_and(|item| item.same_item_same_components(stack))
                    }) {
                        let bar = if source >= 9 { 8 } else { source };
                        if source >= 9 {
                            self.item_scroller_click_slot(Some(source), bar as i32, Input::Swap);
                        }
                        self.item_scroller_click_slot(Some(target), bar as i32, Input::Swap);
                        if source >= 9 {
                            self.item_scroller_click_slot(Some(source), bar as i32, Input::Swap);
                        }
                        changed = true;
                    }
                }
                continue;
            }
            let mut next = 0;
            for _ in 0..inventory.len() {
                let source = inventory
                    .iter()
                    .copied()
                    .filter_map(|source| {
                        self.slot_view(source)
                            .filter(|item| item.same_item_same_components(stack))
                            .map(|item| (source, item.count))
                    })
                    .max_by_key(|&(_, count)| {
                        if fill {
                            count
                        } else {
                            // Single sets prefer the smallest stack that supplies all slots, then the largest partial stack.
                            let needed = targets.len() as u32;
                            if count >= needed {
                                u32::MAX - count
                            } else {
                                count
                            }
                        }
                    });
                let Some((source, count)) = source else { break };
                self.item_scroller_pick(source, false);
                if self
                    .carried
                    .as_ref()
                    .is_none_or(|held| !held.same_item_same_components(stack))
                {
                    break;
                }
                if fill {
                    let open: Vec<_> = targets
                        .iter()
                        .copied()
                        .filter(|&t| self.item_scroller_room(t, stack))
                        .collect();
                    if !open.is_empty() {
                        let mut ops = vec![(None, 0, Input::QuickCraft)];
                        ops.extend(
                            open.into_iter()
                                .map(|target| (Some(target), 1, Input::QuickCraft)),
                        );
                        ops.push((None, 2, Input::QuickCraft));
                        self.item_scroller_buffer_clicks(|game| game.menu_ops(&ops));
                    }
                } else {
                    while next < targets.len() && self.carried.is_some() {
                        let target = targets[next];
                        if self.item_scroller_room(target, stack) {
                            self.item_scroller_pick(target, true);
                        }
                        next += 1;
                    }
                }
                let after = self.carried.as_ref().map_or(0, |held| held.count);
                if self.carried.is_some() {
                    self.item_scroller_pick(source, false);
                }
                changed |= after < count;
                if after >= count || (!fill && next >= targets.len()) || self.carried.is_some() {
                    break;
                }
            }
        }
        changed
    }

    fn item_scroller_craft_all(&mut self, recipe: &Recipe) {
        for _ in 0..1024 {
            let grid = self.craft_grid.clone();
            if self
                .craft_result()
                .is_none_or(|stack| !stack.same_item_same_components(&recipe.result))
            {
                break;
            }
            self.item_scroller_quick(200);
            if self.craft_grid == grid
                || self
                    .craft_result()
                    .is_some_and(|out| out.same_item_same_components(&recipe.result))
            {
                break;
            }
            if !self.item_scroller_fill_grid(recipe, true, false) {
                break;
            }
        }
    }

    fn item_scroller_drop_everywhere(&mut self, item: &ItemStack) {
        for id in self.item_scroller_slots() {
            if self
                .slot_view(id)
                .is_some_and(|s| s.same_item_same_components(item))
            {
                self.item_scroller_click_slot(Some(id), 1, Input::Throw);
            }
        }
    }

    fn item_scroller_throw_craft_results(&mut self, recipe: &Recipe) {
        for id in self.item_scroller_slots().into_iter().filter(|&i| i != 200) {
            if self
                .slot_view(id)
                .is_some_and(|item| item.same_item_same_components(&recipe.result))
            {
                self.item_scroller_click_slot(Some(id), 1, Input::Throw);
            }
        }
    }

    fn item_scroller_drop_crafts(&mut self, limit: usize) {
        for _ in 0..limit {
            let grid = self.craft_grid.clone();
            if self.craft_result().is_none() {
                break;
            }
            self.item_scroller_click_slot(Some(200), 1, Input::Throw);
            if self.craft_grid == grid {
                break;
            }
        }
    }

    pub(super) fn item_scroller_recipe_tick(&mut self) {
        let state = &self.atlas_ports.item_scroller;
        let save = state.config.general("craftingRecipesSaveToFile");
        let global = state.config.general("craftingRecipesSaveFileIsGlobal");
        let path = if save {
            world_key(self).map(|world| {
                let name = if global {
                    "recipes.nbt".to_owned()
                } else {
                    format!("recipes_{world}.nbt")
                };
                Self::game_dir().join("itemscroller").join(name)
            })
        } else {
            None
        };
        let state = &mut self.atlas_ports.item_scroller.recipes;
        state.book_cooldown = state.book_cooldown.saturating_sub(1);
        if state.file != path {
            let mut replacement = State::default();
            replacement.file = path;
            if let Some(file) = replacement.file.clone()
                && let Err(error) = replacement.load(&file)
                && error.kind() != io::ErrorKind::NotFound
            {
                log::warn!("Item Scroller could not read recipes: {error}");
            }
            *state = replacement;
        }
        let config = &self.atlas_ports.item_scroller.config;
        let mass =
            self.atlas_ports.item_scroller.held("massCraft") || config.general("massCraftHold");
        let swaps = config.general("massCraftSwapsOnly");
        let book = config.general("massCraftUseRecipeBook");
        let limit = config.number("massCraftIterations").clamp(1, 256);
        let cadence = config.number("massCraftInterval").clamp(1, 60);
        let carpet = config.general("carpetCtrlQCraftingEnabledOnServer");
        if !mass
            || !self.item_scroller_enabled()
            || !self.item_scroller_crafting()
            || self.carried.is_some()
            || self.atlas_item_scroller_blocks_other_clicks()
        {
            return;
        }
        let state = &mut self.atlas_ports.item_scroller.recipes;
        state.ticker += 1;
        if state.ticker < cadence {
            return;
        }
        state.ticker = 0;
        let Some(recipe) = state.selected() else {
            return;
        };
        let book_id = if book {
            self.item_scroller_recipe_id(&recipe.result)
        } else {
            None
        };
        for _ in 0..limit {
            if book_id.is_none() {
                self.item_scroller_throw_craft_results(&recipe);
            }
            if !self.item_scroller_clear_grid(Some(&recipe), true) {
                break;
            }
            let before = self.craft_grid.clone();
            if let Some(book_id) = book_id {
                if self.craft_result().is_none_or(|s| !s.same_item_same_components(&recipe.result)) {
                    let state = &mut self.atlas_ports.item_scroller.recipes;
                    if state.book_cooldown != 0 || self.atlas_item_scroller_blocks_other_clicks() {
                        break;
                    }
                    if self.remote.is_some() {
                        self.atlas_ports.item_scroller.recipes.book_cooldown = 20;
                        let _ = self.recipe_place(book_id, true);
                        break;
                    }
                    let _ = self.recipe_place(book_id, true);
                }
                self.atlas_ports.item_scroller.recipes.book_cooldown = 0;
            } else {
                self.item_scroller_fill_grid(&recipe, true, swaps);
            }
            if self
                .craft_result()
                .is_none_or(|s| !s.same_item_same_components(&recipe.result))
            {
                break;
            }
            if swaps || book_id.is_some() {
                self.item_scroller_quick(200);
            }
            if !swaps {
                self.item_scroller_drop_crafts(if carpet { 1 } else { 1024 });
            }
            if self.craft_grid == before || self.atlas_item_scroller_blocks_other_clicks() {
                break;
            }
        }
        if book_id.is_some() {
            self.item_scroller_throw_craft_results(&recipe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_page_keeps_the_original_two_columns_and_number_gutter() {
        let layout = Layout::new(150.0, 240.0).unwrap();
        let (x, y) = layout.entry(0);
        assert_eq!(y, layout.y);
        assert_eq!(layout.entry(9).1, y);
        assert_eq!(
            layout.entry(9).0 - x,
            (48.0 * layout.scale).trunc() - (16.0 * layout.scale).trunc()
        );
        assert!(layout.entry(1).1 > y);
    }
}

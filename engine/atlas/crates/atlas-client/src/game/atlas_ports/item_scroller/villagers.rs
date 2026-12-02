//! Villager trade ordering, favorites and bulk trading from Item Scroller.
use super::{Game, Screen, recipes};
use crate::game::{
    stations::{INPUT, RESULT},
    trading::{MerchantState, SHIFT},
};
use atlas_client::{hud::HudBatch, merchant::MerchantOffer};
use atlas_world::nbt::Tag;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
};
use winit::event::MouseButton;

#[derive(Default)]
struct Villager {
    scroll: usize,
    favorites: Vec<usize>,
}

#[derive(Clone, PartialEq)]
struct TradeType([String; 3]);

impl TradeType {
    fn from_offer(offer: &MerchantOffer) -> Self {
        Self([
            offer.base_cost_a.stack.item.to_string(),
            offer
                .cost_b
                .as_ref()
                .map_or_else(|| "minecraft:air".to_owned(), |c| c.stack.item.to_string()),
            offer.result.item.to_string(),
        ])
    }

    fn matches(&self, offer: &MerchantOffer) -> bool {
        self.0[0] == offer.base_cost_a.stack.item.as_ref()
            && self.0[1]
                == offer
                    .cost_b
                    .as_ref()
                    .map_or("minecraft:air", |c| c.stack.item.as_ref())
            && self.0[2] == offer.result.item.as_ref()
    }

    fn from_tag(tag: &Tag) -> Option<Self> {
        fn item(tag: &Tag, field: &str) -> String {
            match tag.get(field) {
                Some(Tag::String(id)) => id.to_string_lossy(),
                _ => "minecraft:air".to_owned(),
            }
        }
        let items = [item(tag, "Buy1"), item(tag, "Buy2"), item(tag, "Sell")];
        items
            .iter()
            .any(|i| i != "minecraft:air")
            .then_some(Self(items))
    }

    fn tag(&self) -> Tag {
        Tag::compound(
            ["Buy1", "Buy2", "Sell"]
                .into_iter()
                .zip(&self.0)
                .map(|(key, item)| (key, Tag::String(item.as_str().into()))),
        )
    }
}

#[derive(Default)]
pub(super) struct State {
    file: Option<PathBuf>,
    data: BTreeMap<u128, Villager>,
    global: Vec<TradeType>,
    selected: Option<u128>,
    attempted: VecDeque<usize>,
    waiting: u8,
    pending_restore: bool,
}

impl State {
    fn load(&mut self, file: Option<PathBuf>) {
        if self.file == file {
            return;
        }
        *self = Self {
            file,
            ..Self::default()
        };
        let Some(path) = &self.file else { return };
        let tag = match recipes::read_storage(path) {
            Ok(tag) => tag,
            Err(err) => {
                if err.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("Item Scroller could not read villager favorites: {err}");
                }
                return;
            }
        };
        if let Some(Tag::List(data)) = tag.get("VillagerData") {
            for entry in data {
                let (Some(Tag::Long(high)), Some(Tag::Long(low))) =
                    (entry.get("UUIDM"), entry.get("UUIDL"))
                else {
                    continue;
                };
                let uuid = ((*high as u64 as u128) << 64) | *low as u64 as u128;
                let scroll = match entry.get("ListPosition") {
                    Some(Tag::Int(i)) => usize::try_from(*i).unwrap_or(0),
                    _ => 0,
                };
                let favorites = match entry.get("Favorites") {
                    Some(Tag::List(list)) => list
                        .iter()
                        .filter_map(|tag| match tag {
                            Tag::Int(i) => usize::try_from(*i).ok(),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                self.data.insert(uuid, Villager { scroll, favorites });
            }
        }
        if let Some(Tag::List(global)) = tag.get("GlobalFavorites") {
            self.global = global.iter().filter_map(TradeType::from_tag).collect();
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let villagers = self
            .data
            .iter()
            .map(|(uuid, villager)| {
                Tag::compound([
                    ("UUIDM", Tag::Long((uuid >> 64) as i64)),
                    ("UUIDL", Tag::Long(*uuid as i64)),
                    ("ListPosition", Tag::Int(villager.scroll as i32)),
                    (
                        "Favorites",
                        Tag::List(
                            villager
                                .favorites
                                .iter()
                                .map(|&i| Tag::Int(i as i32))
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect();
        let global = self.global.iter().map(TradeType::tag).collect();
        let tag = Tag::compound([
            ("VillagerData", Tag::List(villagers)),
            ("GlobalFavorites", Tag::List(global)),
        ]);
        if let Err(error) = recipes::write_storage(file, tag) {
            log::warn!("Item Scroller could not save villager favorites: {error}");
        }
    }

    fn favorites(&self, offers: &[MerchantOffer], global: bool) -> (Vec<usize>, bool) {
        if let Some(data) = self.selected.and_then(|uuid| self.data.get(&uuid))
            && !data.favorites.is_empty()
        {
            return (
                data.favorites
                    .iter()
                    .copied()
                    .filter(|&i| i < offers.len())
                    .collect(),
                false,
            );
        }
        if !global {
            return (Vec::new(), false);
        }
        (
            self.global
                .iter()
                .filter_map(|favorite| offers.iter().rposition(|offer| favorite.matches(offer)))
                .collect(),
            true,
        )
    }
}

fn toggle<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if let Some(i) = list.iter().position(|entry| *entry == value) {
        list.remove(i);
    } else {
        list.push(value);
    }
}

impl Game<'_> {
    fn item_scroller_villager_features(&self) -> bool {
        self.item_scroller_enabled()
            && self
                .atlas_ports
                .item_scroller
                .config
                .toggle("enableVillagerTradeFeatures")
    }

    fn item_scroller_merchant(&self) -> Option<&MerchantState> {
        self.station.as_ref()?.merchant.as_deref()
    }

    pub(in crate::game) fn item_scroller_merchant_open(&mut self, merchant: &mut MerchantState) {
        if !self.item_scroller_villager_features() {
            return;
        }
        let uuid = merchant
            .mob
            .and_then(|entity| self.persist.uuids.get(&entity).copied())
            .map(atlas_client::save::uuid_text)
            .or_else(|| {
                self.remote
                    .as_ref()
                    .and_then(|_| self.crosshair_entity_uuid())
            })
            .and_then(|text| u128::from_str_radix(&text.replace('-', ""), 16).ok());
        let file = recipes::world_key(self).map(|key| {
            Self::game_dir()
                .join("itemscroller")
                .join(format!("villager_data_{key}.nbt"))
        });
        let remember = self
            .atlas_ports
            .item_scroller
            .config
            .general("villagerTradeListRememberScrollPosition");
        let state = &mut self.atlas_ports.item_scroller.villagers;
        state.load(file);
        state.selected = uuid;
        state.attempted.clear();
        state.waiting = 0;
        state.pending_restore = remember && merchant.session.offers.is_empty() && uuid.is_some();
        if remember && let Some(data) = uuid.and_then(|uuid| state.data.get(&uuid)) {
            merchant.scroll = data
                .scroll
                .min(merchant.session.offers.len().saturating_sub(7));
        }
    }

    pub(in crate::game) fn item_scroller_trade_order(
        &self,
        offers: &[MerchantOffer],
    ) -> Vec<usize> {
        if !self.item_scroller_villager_features() {
            return (0..offers.len()).collect();
        }
        let state = &self.atlas_ports.item_scroller;
        let (mut favorites, _) = state.villagers.favorites(
            offers,
            state.config.general("villagerTradeUseGlobalFavorites"),
        );
        let rest: Vec<usize> = (0..offers.len())
            .filter(|i| !favorites.contains(i))
            .collect();
        favorites.extend(rest);
        favorites
    }

    pub(super) fn item_scroller_merchant_result(&self, slot: usize) -> bool {
        slot == RESULT && self.item_scroller_merchant().is_some()
    }

    pub(super) fn item_scroller_trade_click(&mut self, button: MouseButton) -> bool {
        if !self.item_scroller_villager_features()
            || !matches!(button, MouseButton::Right | MouseButton::Middle)
        {
            return false;
        }
        let Some(merchant) = self.item_scroller_merchant() else {
            return false;
        };
        let Some(renderer) = &self.renderer else {
            return false;
        };
        let batch = HudBatch::new([renderer.config.width, renderer.config.height]);
        let (ox, oy) = self.inventory_origin(&batch);
        let (x, y) = (self.cursor.0 - ox - SHIFT, self.cursor.1 - oy - 18.0);
        if !(5.0..93.0).contains(&x) || !(0.0..140.0).contains(&y) {
            return false;
        }
        let row = merchant.scroll + (y / 20.0) as usize;
        let Some(&index) = self
            .item_scroller_trade_order(&merchant.session.offers)
            .get(row)
        else {
            return false;
        };
        if button == MouseButton::Right {
            if self.carried.is_none() {
                self.item_scroller_start_trading([index]);
            }
        } else {
            let favorite = TradeType::from_offer(&merchant.session.offers[index]);
            let global = self
                .atlas_ports
                .item_scroller
                .held("modifierToggleVillagerGlobalFavorite");
            let state = &mut self.atlas_ports.item_scroller.villagers;
            if global {
                toggle(&mut state.global, favorite);
            } else if let Some(uuid) = state.selected {
                toggle(&mut state.data.entry(uuid).or_default().favorites, index);
            }
            state.save();
        }
        true
    }

    pub(super) fn item_scroller_trade_favorites(&mut self) -> bool {
        if !self.item_scroller_villager_features() || self.carried.is_some() {
            return false;
        }
        let Some(merchant) = self.item_scroller_merchant() else {
            return false;
        };
        let state = &self.atlas_ports.item_scroller;
        let (offers, _) = state.villagers.favorites(
            &merchant.session.offers,
            state.config.general("villagerTradeUseGlobalFavorites"),
        );
        self.item_scroller_start_trading(offers);
        true
    }

    fn item_scroller_start_trading(&mut self, offers: impl IntoIterator<Item = usize>) {
        let state = &mut self.atlas_ports.item_scroller.villagers;
        state.attempted = offers.into_iter().collect();
        state.waiting = 0;
    }

    pub(super) fn item_scroller_trade_tick(&mut self) {
        if !self.item_scroller_villager_features()
            || self.screen != Screen::Inventory
            || self.item_scroller_merchant().is_none()
        {
            self.atlas_ports.item_scroller.villagers.attempted.clear();
            return;
        }
        let remember = self
            .atlas_ports
            .item_scroller
            .config
            .general("villagerTradeListRememberScrollPosition");
        let queued = self.atlas_item_scroller_blocks_other_clicks();
        let state = &mut self.atlas_ports.item_scroller.villagers;
        let Some(merchant) = self
            .station
            .as_mut()
            .and_then(|s| s.merchant.as_deref_mut())
        else {
            return;
        };
        if remember
            && !merchant.session.offers.is_empty()
            && let Some(uuid) = state.selected
        {
            let data = state.data.entry(uuid).or_default();
            if state.pending_restore {
                merchant.scroll = data
                    .scroll
                    .min(merchant.session.offers.len().saturating_sub(7));
                state.pending_restore = false;
            } else if data.scroll != merchant.scroll {
                data.scroll = merchant.scroll;
                state.save();
            }
        }
        let Some(&index) = state.attempted.front().filter(|_| !queued) else {
            return;
        };
        if self.carried.is_some() {
            state.attempted.clear();
            return;
        }
        if state.waiting == 0 {
            state.waiting = if self.remote.is_some() { 30 } else { 1 };
            self.try_move_items(index);
            return;
        }
        state.waiting -= 1;
        let remaining = state.waiting;
        let expected = merchant
            .session
            .offers
            .get(index)
            .filter(|offer| !offer.out_of_stock())
            .cloned();
        if let Some(offer) = expected {
            let a = self.slot_view(INPUT);
            let b = self.slot_view(INPUT + 1);
            let valid = offer.satisfied_by(self.items(), a.as_ref(), b.as_ref())
                && self
                    .slot_view(RESULT)
                    .is_some_and(|stack| stack.same_item_same_components(&offer.result));
            if valid && self.item_scroller_quick(RESULT) {
                self.atlas_ports.item_scroller.villagers.waiting = 0;
                return;
            }
        }
        if remaining == 0 {
            let state = &mut self.atlas_ports.item_scroller.villagers;
            state.attempted.pop_front();
            if state.attempted.is_empty() {
                self.item_scroller_clear_trade_input();
            }
        }
    }

    fn item_scroller_clear_trade_input(&mut self) {
        self.item_scroller_quick(INPUT);
        self.item_scroller_quick(INPUT + 1);
    }

    pub(super) fn item_scroller_trade_wheel(&mut self, out: bool, full: bool) -> bool {
        if out {
            if full {
                if self.slot_view(RESULT).is_some() {
                    self.item_scroller_quick(RESULT);
                } else {
                    self.item_scroller_clear_trade_input();
                }
            } else {
                self.item_scroller_take_result(RESULT);
            }
            return true;
        }
        let Some(merchant) = self.item_scroller_merchant() else {
            return false;
        };
        let Some(offer) = merchant.session.offers.get(merchant.session.selection_hint) else {
            return true;
        };
        let costs = [Some(offer.cost_a(self.items())), offer.cost_b()];
        for (index, cost) in costs.into_iter().enumerate() {
            let Some(cost) = cost else { continue };
            let target = INPUT + index;
            if self
                .slot_view(target)
                .is_some_and(|stack| !stack.same_item_same_components(&cost))
            {
                self.item_scroller_quick(target);
            }
            for source in 0..36 {
                let Some(stack) = self.slot_view(source) else {
                    continue;
                };
                if !stack.same_item_same_components(&cost)
                    || !self.item_scroller_room(target, &stack)
                {
                    continue;
                }
                if full {
                    self.item_scroller_move_stack_to(source, &[target], false);
                } else {
                    self.item_scroller_split_move(source, target, &stack);
                    break;
                }
            }
        }
        true
    }

    pub(super) fn item_scroller_render_trades(&self, batch: &mut HudBatch) {
        if !self.item_scroller_villager_features() {
            return;
        }
        let Some(merchant) = self.item_scroller_merchant() else {
            return;
        };
        let state = &self.atlas_ports.item_scroller;
        let (favorites, global) = state.villagers.favorites(
            &merchant.session.offers,
            state.config.general("villagerTradeUseGlobalFavorites"),
        );
        let count = favorites.len().saturating_sub(merchant.scroll).min(7);
        let (x, y) = self.inventory_origin(batch);
        let colors = if global {
            [0, 0xFFD214CB, 0xFFE814E1, 0xFFF80EF0]
        } else {
            [0, 0xFFE0CA11, 0xFFF9E011, 0xFFFFE400]
        };
        let icon = [
            [0, 0, 1, 0, 0],
            [0, 1, 2, 1, 0],
            [1, 2, 3, 2, 1],
            [0, 1, 2, 1, 0],
            [0, 0, 1, 0, 0],
        ];
        for row in 0..count {
            for (j, pixels) in icon.iter().enumerate() {
                for (i, &level) in pixels.iter().enumerate() {
                    if level != 0 {
                        let px = x + SHIFT + 86.0 + i as f32;
                        let py = y + 20.0 * (row + 1) as f32 + j as f32;
                        batch.fill(&self.gui.atlas, px, py, 1.0, 1.0, colors[level]);
                    }
                }
            }
        }
    }
}

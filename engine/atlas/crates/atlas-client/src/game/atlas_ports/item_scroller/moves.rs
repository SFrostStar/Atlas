//! Slot grouping, scroll transfer, drag and sort operations.
use super::{Game, Screen};
use atlas_client::{items::ItemStack, menu::Input, stations::hover_name};
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Amount {
    One,
    LeaveOne,
    Stack,
    Matching,
    Everything,
}

#[derive(Clone, Copy)]
pub(super) enum Move {
    Other(Amount),
    Vertical(bool, Amount),
    Drop(Amount),
}

impl Move {
    pub(super) fn once(self) -> bool {
        matches!(
            self,
            Self::Other(Amount::One) | Self::Vertical(_, Amount::One) | Self::Drop(Amount::One)
        )
    }
}

pub(super) fn wheel_mode(everything: bool, matching: bool, stack: bool) -> Amount {
    if everything {
        Amount::Everything
    } else if matching {
        Amount::Matching
    } else if stack {
        Amount::Stack
    } else {
        Amount::One
    }
}

fn inventory(slot: usize) -> u8 {
    match slot {
        0..36 | 500..505 => 0,
        100..109 => 1,
        200 => 2,
        _ => 3,
    }
}

pub(super) fn same_inventory(a: usize, b: usize, split_hotbar: bool) -> bool {
    let group = inventory(a);
    group == inventory(b)
        && (!split_hotbar || group != 0 || a == 504 || b == 504 || (a < 9) == (b < 9))
}

impl Game<'_> {
    pub(super) fn item_scroller_slots(&mut self) -> Vec<usize> {
        let ids = self.slots();
        let mut slots = Vec::new();
        self.menu_session(|_, _, to_menu| {
            slots = ids
                .iter()
                .filter_map(|&slot| to_menu(slot).map(|index| (index, slot)))
                .collect();
            Some(false)
        });
        slots.sort_unstable_by_key(|&(index, _)| index);
        slots.into_iter().map(|(_, slot)| slot).collect()
    }

    pub(super) fn item_scroller_click_slot(
        &mut self,
        slot: Option<usize>,
        button: i32,
        input: Input,
    ) -> bool {
        let handled = if slot == Some(200) && self.remote.is_none() && input != Input::QuickMove {
            // The local vanilla input path handles pickup itself. Here the menu
            // engine also supplies the result slot's drop and repeat behavior.
            self.menu_session(|menu, env, to_menu| {
                let result = to_menu(200)? as i32;
                Some(menu.click(env, result, button, input).is_ok())
            })
        } else {
            self.item_scroller_buffer_clicks(|game| game.menu_click(slot, button, input))
        };
        if handled && let Some(key) = self.container {
            self.container_changed(key);
        }
        handled
    }

    pub(super) fn item_scroller_pick(&mut self, slot: usize, right: bool) {
        self.item_scroller_click_slot(Some(slot), i32::from(right), Input::Pickup);
    }

    pub(super) fn item_scroller_quick(&mut self, slot: usize) -> bool {
        let before = self.slot_view(slot).map_or(0, |stack| stack.count);
        self.item_scroller_click_slot(Some(slot), 0, Input::QuickMove);
        before != self.slot_view(slot).map_or(0, |stack| stack.count)
    }

    fn item_scroller_slot_rule(&mut self, slot: usize, probe: &ItemStack) -> (bool, bool, u32) {
        let mut response = (false, false, 0);
        self.menu_session(|menu, env, to_menu| {
            let index = to_menu(slot)?;
            response = (
                menu.may_pickup(env, index),
                menu.may_place(env, index, probe),
                menu.slot_max(env, index, probe),
            );
            Some(false)
        });
        response
    }

    pub(super) fn item_scroller_room(&mut self, slot: usize, stack: &ItemStack) -> bool {
        if self.item_scroller_slot_blacklisted(slot) {
            return false;
        }
        let (_, allowed, max) = self.item_scroller_slot_rule(slot, stack);
        allowed
            && self.slot_view(slot).map_or(max > 0, |have| {
                have.same_item_same_components(stack) && have.count < max
            })
    }

    fn item_scroller_can_take(&mut self, slot: usize, stack: &ItemStack) -> bool {
        !self.item_scroller_slot_blacklisted(slot) && self.item_scroller_slot_rule(slot, stack).0
    }

    pub(super) fn item_scroller_one_in(&mut self, slot: usize) {
        let Some(target) = self.slot_view(slot) else {
            return;
        };
        if !self.item_scroller_room(slot, &target) {
            return;
        }
        for source in self.item_scroller_slots().into_iter().rev() {
            if same_inventory(slot, source, false) {
                continue;
            }
            let Some(stack) = self
                .slot_view(source)
                .filter(|s| s.same_item_same_components(&target))
            else {
                continue;
            };
            let (take, place, _) = self.item_scroller_slot_rule(source, &stack);
            if take && (stack.count == 1 || place) {
                self.item_scroller_split_move(source, slot, &stack);
                return;
            }
        }
    }

    pub(super) fn item_scroller_split_move(
        &mut self,
        source: usize,
        target: usize,
        stack: &ItemStack,
    ) {
        if self.carried.is_some() || !self.item_scroller_room(target, stack) {
            return;
        }
        self.item_scroller_pick(source, stack.count > 1);
        if self
            .carried
            .as_ref()
            .is_some_and(|held| held.same_item_same_components(stack))
        {
            self.item_scroller_pick(target, true);
        }
        if self.carried.is_some() {
            self.item_scroller_pick(source, false);
        }
    }

    pub(super) fn item_scroller_one_out(&mut self, slot: usize) {
        let Some(stack) = self.slot_view(slot) else {
            return;
        };
        let (take, place, _) = self.item_scroller_slot_rule(slot, &stack);
        if !take || (stack.count > 1 && !place) || self.carried.is_some() {
            return;
        }
        if stack.count > self.max_stack(&stack) {
            let target = self.item_scroller_slots().into_iter().find(|&other| {
                !same_inventory(slot, other, false) && self.item_scroller_room(other, &stack)
            });
            if let Some(target) = target {
                self.item_scroller_split_move(slot, target, &stack);
            }
            return;
        }
        if stack.count > 1 {
            self.item_scroller_pick(slot, false);
            if self.slot_view(slot).is_some() {
                self.item_scroller_pick(slot, false);
                return;
            }
            self.item_scroller_pick(slot, true);
        }
        self.item_scroller_quick(slot);
        if self.carried.is_some() {
            self.item_scroller_pick(slot, false);
        }
    }

    pub(super) fn item_scroller_move_stacks(
        &mut self,
        slot: usize,
        matching: bool,
        out: bool,
        first: bool,
    ) {
        if self.carried.is_some() {
            return;
        }
        let reference = self.slot_view(slot);
        let fallback = self
            .atlas_ports
            .item_scroller
            .config
            .toggle("enableScrollingStacksFallback");
        let slots = self.item_scroller_slots();
        for &source in slots.iter().rev() {
            if source == slot || same_inventory(slot, source, false) != out {
                continue;
            }
            let Some(stack) = self.slot_view(source) else {
                continue;
            };
            if matching
                && !reference
                    .as_ref()
                    .is_some_and(|r| r.same_item_same_components(&stack))
            {
                continue;
            }
            if self.item_scroller_can_take(source, &stack)
                && !self.item_scroller_quick(source)
                && fallback
            {
                let targets: Vec<_> = slots
                    .iter()
                    .copied()
                    .filter(|&target| same_inventory(target, source, false) != out)
                    .collect();
                self.item_scroller_move_stack_to(source, &targets, false);
            }
            if first {
                return;
            }
        }
        if out
            && let Some(stack) = reference
            && self.item_scroller_can_take(slot, &stack)
            && !self.item_scroller_quick(slot)
            && fallback
        {
            let targets: Vec<_> = slots
                .into_iter()
                .filter(|&target| !same_inventory(target, slot, false))
                .collect();
            self.item_scroller_move_stack_to(slot, &targets, false);
        }
    }

    pub(super) fn item_scroller_move_stack_to(
        &mut self,
        slot: usize,
        targets: &[usize],
        leave_one: bool,
    ) -> Option<usize> {
        let stack = self.slot_view(slot)?;
        if self.carried.is_some() || !self.item_scroller_can_take(slot, &stack) {
            return None;
        }
        if leave_one && (stack.count < 2 || !self.item_scroller_slot_rule(slot, &stack).1) {
            return None;
        }
        self.item_scroller_pick(slot, false);
        if !self
            .carried
            .as_ref()
            .is_some_and(|held| held.same_item_same_components(&stack))
        {
            return None;
        }
        if leave_one {
            self.item_scroller_pick(slot, true);
        }
        let mut last = None;
        for &target in targets {
            let Some(held) = self.carried.clone() else {
                break;
            };
            if self.item_scroller_room(target, &held) {
                self.item_scroller_pick(target, false);
                last = Some(target);
            }
        }
        if self.carried.is_some() {
            self.item_scroller_pick(slot, false);
        }
        last
    }

    fn item_scroller_leave_one_out(&mut self, slot: usize, stack: &ItemStack) {
        if stack.count < 2
            || stack.count > self.max_stack(stack)
            || !self.item_scroller_slot_rule(slot, stack).1
        {
            return;
        }
        let slots = self.item_scroller_slots();
        let spare = slots.iter().copied().find(|&other| {
            other != slot
                && same_inventory(other, slot, true)
                && self.item_scroller_room(other, stack)
                && self.item_scroller_slot_rule(other, stack).0
        });
        if let Some(spare) = spare {
            self.item_scroller_pick(slot, true);
            let Some(n) = self.carried.as_ref().map(|held| held.count) else {
                return;
            };
            self.item_scroller_pick(spare, true);
            let moved = self.carried.as_ref().is_none_or(|held| held.count < n);
            if self.carried.is_some() {
                self.item_scroller_pick(slot, false);
            }
            if moved {
                self.item_scroller_quick(slot);
                self.item_scroller_pick(spare, true);
                if self.carried.is_some() {
                    self.item_scroller_pick(slot, true);
                    if self.carried.is_some() {
                        self.item_scroller_pick(spare, false);
                    }
                }
                return;
            }
        }
        let plain = self.craft_size == 2 && self.container.is_none() && self.station.is_none();
        let mut targets: Vec<_> = slots
            .into_iter()
            .filter(|&target| {
                !same_inventory(slot, target, plain) && self.item_scroller_room(target, stack)
            })
            .collect();
        targets.sort_by_key(|&target| self.slot_view(target).is_some());
        if !targets.is_empty() {
            self.item_scroller_move_stack_to(slot, &targets, true);
        }
    }

    pub(super) fn item_scroller_drop_matching(&mut self, slot: usize, reference: &ItemStack) {
        for other in self.item_scroller_slots() {
            if same_inventory(slot, other, false)
                && self
                    .slot_view(other)
                    .is_some_and(|stack| stack.same_item_same_components(reference))
            {
                self.item_scroller_click_slot(Some(other), 1, Input::Throw);
            }
        }
    }

    fn item_scroller_vertical(
        &mut self,
        slot: usize,
        source: &ItemStack,
        up: bool,
        amount: Amount,
    ) {
        let y = self.slot_position(slot).1;
        let slots = self.item_scroller_slots();
        let order = |game: &Self, slots: &mut Vec<usize>, direction| {
            slots.sort_by(|&a, &b| {
                let pa = game.slot_position(a);
                let pb = game.slot_position(b);
                if direction {
                    pa.1.total_cmp(&pb.1)
                } else {
                    pb.1.total_cmp(&pa.1)
                }
                .then(pa.0.total_cmp(&pb.0))
            });
        };
        let mut targets: Vec<_> = slots
            .iter()
            .copied()
            .filter(|&target| {
                let target_y = self.slot_position(target).1;
                target_y != y && (target_y < y) == up && self.item_scroller_room(target, source)
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        order(self, &mut targets, up);
        match amount {
            Amount::One => self.item_scroller_split_move(slot, targets[0], source),
            Amount::Matching => {
                let mut sources: Vec<_> = slots
                    .iter()
                    .copied()
                    .filter(|&s| {
                        same_inventory(s, slot, true)
                            && self
                                .slot_view(s)
                                .is_some_and(|stack| stack.same_item_same_components(source))
                    })
                    .collect();
                let mut targets: Vec<_> = slots
                    .into_iter()
                    .filter(|&s| self.slot_view(s).is_none() || sources.contains(&s))
                    .collect();
                order(self, &mut sources, !up);
                order(self, &mut targets, up);
                for source in sources {
                    let Some(last) = self.item_scroller_move_stack_to(source, &targets, false)
                    else {
                        break;
                    };
                    if last == source
                        || (self.slot_position(last).1 > self.slot_position(source).1) == up
                    {
                        break;
                    }
                }
            }
            _ => {
                self.item_scroller_move_stack_to(slot, &targets, amount == Amount::LeaveOne);
            }
        }
    }

    pub(super) fn item_scroller_drag_step(&mut self, slot: usize, action: Move) -> bool {
        if self.screen == Screen::Creative && !self.creative_inventory_open() && slot >= 9 {
            return false;
        }
        let Some(stack) = self.slot_view(slot) else {
            return false;
        };
        if self.carried.is_some() || !self.item_scroller_can_take(slot, &stack) {
            return false;
        }
        match action {
            Move::Other(Amount::One) => self.item_scroller_one_out(slot),
            Move::Other(Amount::LeaveOne) if self.screen != Screen::Creative => {
                self.item_scroller_leave_one_out(slot, &stack)
            }
            Move::Other(Amount::LeaveOne) if !self.creative_inventory_open() => {
                self.item_scroller_pick(slot, false);
                self.item_scroller_pick(slot, true);
                self.item_scroller_pick(crate::game::Creative::DISPLAY, false);
            }
            Move::Other(Amount::Stack) => {
                self.item_scroller_quick(slot);
            }
            Move::Other(Amount::Matching) if self.screen != Screen::Creative => {
                self.item_scroller_move_stacks(slot, true, true, false)
            }
            Move::Drop(Amount::LeaveOne) => {
                self.item_scroller_pick(slot, false);
                self.item_scroller_pick(slot, true);
                if self.carried.is_some() {
                    self.item_scroller_click_slot(None, 0, Input::Pickup);
                }
            }
            Move::Drop(amount) => {
                self.item_scroller_click_slot(
                    Some(slot),
                    i32::from(amount != Amount::One),
                    Input::Throw,
                );
            }
            Move::Vertical(up, amount)
                if self.screen != Screen::Creative || amount != Amount::Matching =>
            {
                self.item_scroller_vertical(slot, &stack, up, amount);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn item_scroller_sort(&mut self, hovered: Option<usize>) {
        let Some(hovered) = hovered else { return };
        if self.carried.is_some()
            || self.item_scroller_slot_blacklisted(hovered)
            || (self.screen == Screen::Creative && !self.creative_inventory_open())
            || (inventory(hovered) == 0 && hovered >= 500)
        {
            return;
        }
        let slots: Vec<_> = self
            .item_scroller_slots()
            .into_iter()
            .filter(|&s| {
                same_inventory(s, hovered, true)
                    && inventory(s) != 2
                    && (inventory(s) != 0 || s < 36)
            })
            .collect();
        let views: Vec<_> = slots.iter().map(|&s| self.slot_view(s)).collect();
        // Restricted inputs must not receive another slot's stack by swapping.
        if !views.iter().flatten().all(|stack| {
            slots
                .iter()
                .all(|&s| self.item_scroller_slot_rule(s, stack).1)
        }) {
            return;
        }
        let config = &self.atlas_ports.item_scroller.config;
        let top = config.list("sortTopPriorityInventory");
        let bottom = config.list("sortBottomPriorityInventory");
        let categories = config.list("sortCategoryOrder");
        let method = config
            .get(super::config::Tab::Generic, "sortMethodDefault")
            .as_str()
            .unwrap_or("category_name");
        let clicks = atlas_client::inv_sort::plan_by(
            &views,
            &|a, b| {
                let kind = |stack: &ItemStack| {
                    (
                        stack.item.ends_with("shulker_box"),
                        self.items()
                            .get(&stack.item)
                            .is_some_and(|info| info.bundle),
                    )
                };
                let ka = kind(a);
                let kb = kind(b);
                let names = (
                    hover_name(&self.pack.names, a),
                    hover_name(&self.pack.names, b),
                );
                let priority = |stack: &ItemStack, name: &str| {
                    let pos = |list: &[&str]| {
                        list.iter()
                            .position(|&key| key == name)
                            .or_else(|| list.iter().position(|&key| key == stack.item.as_ref()))
                    };
                    pos(&top)
                        .map(|i| i as i32 - top.len() as i32 - 2)
                        .or_else(|| pos(&bottom).map(|i| (bottom.len() + i) as i32))
                        .unwrap_or(-1)
                };
                let category = |stack: &ItemStack| {
                    let name = self
                        .creative_screen
                        .tabs_containing(stack)
                        .into_iter()
                        .map(|i| {
                            self.creative_screen.tabs[i]
                                .id
                                .as_str()
                                .rsplit(':')
                                .next()
                                .unwrap_or("other")
                        })
                        .find(|name| categories.contains(name))
                        .unwrap_or("other");
                    categories
                        .iter()
                        .position(|&key| key == name)
                        .unwrap_or(usize::MAX)
                };
                let bundle_fullness = |s: &ItemStack| {
                    s.data().map_or(0.0, |data| {
                        data.bundle_contents
                            .iter()
                            .map(|item| f64::from(item.count) / f64::from(self.max_stack(item)))
                            .sum()
                    })
                };
                let box_slots = |s: &ItemStack| {
                    s.data()
                        .and_then(|d| d.other("minecraft:container"))
                        .and_then(|t| {
                            if let atlas_world::nbt::Tag::List(list) = t {
                                Some(list.len())
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0)
                };
                let raw = |stack: &ItemStack| {
                    self.items()
                        .registry_order
                        .iter()
                        .position(|id| id == &stack.item)
                        .unwrap_or(usize::MAX)
                };
                let rarity = |s: &ItemStack| {
                    let default = self.item_rarity(&s.item);
                    match atlas_client::item_tooltip::rarity(s, &default) {
                        "epic" => 3,
                        "rare" => 2,
                        "uncommon" => 1,
                        _ => 0,
                    }
                };
                (config.general("sortShulkerBoxesAtEnd") && ka.0)
                    .cmp(&(config.general("sortShulkerBoxesAtEnd") && kb.0))
                    .then_with(|| {
                        (config.general("sortBundlesAtEnd") && ka.1)
                            .cmp(&(config.general("sortBundlesAtEnd") && kb.1))
                    })
                    .then_with(|| {
                        let (pa, pb) = (priority(a, &names.0), priority(b, &names.1));
                        if pa != -1 || pb != -1 {
                            return pa.cmp(&pb);
                        }
                        if ka.0 && kb.0 {
                            let cmp = box_slots(a).cmp(&box_slots(b));
                            return if config.general("sortShulkerBoxesInverted") {
                                cmp.reverse()
                            } else {
                                cmp
                            };
                        }
                        if ka.1 && kb.1 {
                            let cmp = bundle_fullness(a).total_cmp(&bundle_fullness(b));
                            return if config.general("sortBundlesInverted") {
                                cmp.reverse()
                            } else {
                                cmp
                            };
                        }
                        if method.starts_with("category_") {
                            let cmp = category(a).cmp(&category(b));
                            if cmp != Ordering::Equal {
                                return cmp;
                            }
                        }
                        if a.item != b.item {
                            if method.ends_with("_name") {
                                return names.0.cmp(&names.1);
                            }
                            if method.ends_with("_count") {
                                return b.count.cmp(&a.count).then_with(|| raw(a).cmp(&raw(b)));
                            }
                            if method.ends_with("_rarity") {
                                return rarity(a).cmp(&rarity(b)).then_with(|| raw(a).cmp(&raw(b)));
                            }
                            return raw(a).cmp(&raw(b));
                        }
                        if a.same_item_same_components(b) {
                            b.count.cmp(&a.count)
                        } else {
                            a.damage.cmp(&b.damage).then_with(|| {
                                format!("{:?}", a.extra).cmp(&format!("{:?}", b.extra))
                            })
                        }
                    })
            },
            &|stack| self.max_stack(stack),
        );
        for index in clicks {
            self.item_scroller_pick(slots[index], false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_wheel_modifiers_follow_reference_priority() {
        assert_eq!(wheel_mode(false, false, false), Amount::One);
        assert_eq!(wheel_mode(false, false, true), Amount::Stack);
        assert_eq!(wheel_mode(false, true, true), Amount::Matching);
        assert_eq!(wheel_mode(true, true, true), Amount::Everything);
    }

    #[test]
    fn only_split_the_players_hotbar_for_the_operations_that_require_it() {
        assert!(same_inventory(3, 17, false));
        assert!(!same_inventory(3, 17, true));
        assert!(same_inventory(3, 504, true));
        assert!(!same_inventory(17, 307, false));
        assert!(!same_inventory(101, 200, false));
    }
}

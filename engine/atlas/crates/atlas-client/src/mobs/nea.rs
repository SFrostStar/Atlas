//! Third-person player animation rules from Not Enough Animations 1.12.5 (tr7zw).
//! https://github.com/tr7zw/NotEnoughAnimations/tree/1.12.5
mod settings;

use super::{
    Mob,
    anim::{Poses, State as PoseState},
    living::wrap,
};
use crate::{items::ItemStack, pose::Pose};
use atlas_core::{
    geometry::trig::Mth,
    random::{LegacyRandom, RandomSource},
};
pub use settings::{BowAnimation, HoldUpMode, HoldUpTarget, RotationLock, Settings};
use std::{
    f32::consts::{PI, TAU},
    sync::{Arc, Mutex},
};

pub const ID: &str = "atlas-notenoughanimations";
const LIMBS: [&str; 4] = ["left_arm", "right_arm", "left_leg", "right_leg"];

#[derive(Clone, Copy, Debug, Default)]
pub enum Vehicle {
    #[default]
    None,
    Boat {
        paddles: Option<[[f32; 2]; 2]>,
    },
    Horse {
        phase: f32,
        rears: bool,
    },
    Passenger,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interaction {
    #[default]
    None,
    Pet(u32),
    Hug,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub local: bool,
    pub camera: bool,
    pub first_person: bool,
    /// A ladder or the matching open trapdoor, with the Java-facing body yaw.
    pub ladder: Option<f32>,
    pub on_ground: bool,
    pub sprinting: bool,
    pub burning: bool,
    pub freezing: bool,
    pub fall_speed: Option<f32>,
    pub vehicle: Vehicle,
    pub interaction: Interaction,
    /// Remaining use ticks, in the active hand, for EAT and DRINK.
    pub consume: Option<f32>,
    pub custom_models: [bool; 2],
    pub loaded_crossbows: [bool; 2],
}

#[derive(Debug, Default)]
struct LimbHistory {
    tick: Option<u32>,
    prior: [[f32; 3]; 4],
    goal: [[f32; 3]; 4],
    drawn: [[f32; 3]; 4],
}

#[derive(Clone, Debug)]
pub struct Runtime {
    pub settings: Arc<Settings>,
    sample: Sample,
    hands: [Option<Arc<str>>; 2],
    swap: u8,
    body: [f32; 2],
    smooth: Arc<Mutex<LimbHistory>>,
    sword: Option<ItemStack>,
}

impl Runtime {
    pub fn tick(
        previous: Option<Box<Self>>,
        settings: Arc<Settings>,
        mob: &Mob,
        sample: Sample,
        held_sword: Option<ItemStack>,
    ) -> Box<Self> {
        let hands = [mob.extra.main_hand.clone(), mob.extra.off_hand.clone()];
        let mut state = previous.unwrap_or_else(|| {
            Box::new(Self {
                settings: Arc::clone(&settings),
                sample,
                hands: hands.clone(),
                swap: 0,
                body: [mob.previous_body_yaw, mob.body_yaw],
                smooth: Arc::default(),
                sword: None,
            })
        });
        if settings.item_swap_animation && swapped(&state.hands, &hands) {
            state.swap = 10;
        }
        state.swap = state.swap.saturating_sub(1);
        state.hands = hands;
        state.sample = sample;
        state.settings = settings;
        state.body = state.body_turn(mob);
        if let Some(sword) = held_sword {
            state.sword = Some(sword);
        }
        state
    }

    fn body_turn(&self, mob: &Mob) -> [f32; 2] {
        let mob_extra = &mob.extra;
        let cfg = &self.settings;
        if !mob_extra.passenger
            && cfg.enable_ladder_animation
            && cfg.enable_rotate_to_ladder
            && let Some(facing) = self.sample.ladder
        {
            return [facing; 2];
        }
        if cfg.custom_bow_rotation_lock
            && cfg.bow_animation == BowAnimation::CustomV1
            && active_item(mob) == Some("minecraft:bow")
            && !mob_extra.passenger
        {
            let angle = if using_left(mob) { 40.0 } else { -40.0 };
            return [mob.previous_yaw + angle, mob.yaw + angle];
        }
        if !mob_extra.passenger
            && (self.sample.camera || cfg.apply_rotation_lock_to_everyone)
            && (!self.sample.camera || !cfg.limit_rotation_lock_to_fp || self.sample.first_person)
        {
            let action = cfg.enable_rotation_locking
                && (self.sample.consume.is_some() || mob_extra.blocking);
            if cfg.rotation_lock == RotationLock::Fixed {
                return [mob.previous_head_yaw, mob.head_yaw];
            }
            if cfg.rotation_lock == RotationLock::Smooth || action {
                let delta = wrap(mob.head_yaw - self.body[1]);
                let amount = if delta.abs() > 90.0 { 0.45 } else { 0.5 };
                return [self.body[1], wrap(self.body[1] + delta * amount)];
            }
        }
        let limit = if mob_extra.blocking {
            cfg.max_blocking_angle
        } else {
            cfg.max_normal_angle
        };
        [
            mob.previous_head_yaw
                - wrap(mob.previous_head_yaw - mob.previous_body_yaw).clamp(-limit, limit),
            mob.head_yaw - wrap(mob.head_yaw - mob.body_yaw).clamp(-limit, limit),
        ]
    }

    pub(super) fn body_yaw(&self, alpha: f32) -> f32 {
        self.body[0] + wrap(self.body[1] - self.body[0]) * alpha
    }

    pub(super) fn standing_on_ladder(&self) -> bool {
        self.settings.enable_ladder_animation && self.sample.ladder.is_some()
    }

    pub(super) fn rotating_to_ladder(&self) -> bool {
        self.standing_on_ladder() && self.settings.enable_rotate_to_ladder
    }

    pub(super) fn loaded_crossbow(&self, off_hand: bool) -> bool {
        self.sample.loaded_crossbows[usize::from(off_hand)]
    }

    pub fn map_replaces_item(&self, mob: &Mob, off_hand: bool) -> bool {
        self.settings.enable_in_world_map_rendering
            && !sleeping(mob)
            && !mob.extra.spectator
            && !self.custom_item(off_hand)
            && held(mob, off_hand) == Some("minecraft:filled_map")
    }

    pub fn hide_item(&self, mob: &Mob, off_hand: bool) -> bool {
        if sleeping(mob) {
            return self.settings.dont_hold_items_in_bed;
        }
        let cfg = &self.settings;
        if !cfg.enable_offhand_hiding || self.sample.custom_models[usize::from(off_hand)] {
            return false;
        }
        let main = held(mob, false);
        let projectile = |item: Option<&str>| {
            item.is_some_and(|id| {
                matches!(id, "minecraft:bow" | "minecraft:crossbow")
                    || cfg.hide_items_for_these_bows.contains(id)
            })
        };
        if main == Some("minecraft:shield") || priority_item(main) {
            return false;
        }
        let projectile_hands = [projectile(main), projectile(held(mob, true))];
        let using = mob.extra.using_item > 0;
        let active = usize::from(mob.extra.using_off_hand);
        let two_handed = [0, 1].map(|hand| {
            let id = held(mob, hand != 0);
            matches!(id, Some("minecraft:bow" | "minecraft:crossbow")) && using && active == hand
                || self.sample.loaded_crossbows[hand]
                    && (!using || active != hand)
                    && mob.extra.swing_right_arm.is_none()
        });
        if two_handed[0] {
            return off_hand;
        }
        if two_handed[1] {
            return !off_hand;
        }
        if using || self.sample.loaded_crossbows.contains(&true) {
            return if off_hand {
                projectile_hands[0]
            } else {
                projectile_hands[1] && !projectile_hands[0]
            };
        }
        false
    }

    pub fn custom_item(&self, off_hand: bool) -> bool {
        self.sample.custom_models[usize::from(off_hand)]
    }

    pub fn pet_target(&self, mob: &Mob) -> Option<u32> {
        let Interaction::Pet(target) = self.sample.interaction else {
            return None;
        };
        let main_is_active = !mob.extra.using_off_hand;
        (self.settings.pet_animation
            && !self.resting(mob)
            && !self.two_handed_weapon(mob)
            && !self.gliding(mob)
            && !(self.settings.item_swap_animation && self.swap > 0)
            && !(main_is_active
                && (mob.extra.blocking
                    || priority_item(active_item(mob))
                    || self.settings.enable_eat_drink_animation && self.sample.consume.is_some())))
        .then_some(target)
    }

    fn gliding(&self, mob: &Mob) -> bool {
        mob.extra.fall_flying || mob.extra.avatar_pose == Pose::FallFlying
    }

    fn crawling(&self, mob: &Mob) -> bool {
        self.settings.enable_crawling_animation
            && mob.extra.avatar_pose == Pose::Swimming
            && !mob.fluids.in_water
    }

    fn resting(&self, mob: &Mob) -> bool {
        sleeping(mob)
            || mob.death_time > 0
            || mob.extra.auto_spin_attack
            || mob.extra.avatar_pose == Pose::Swimming && !self.crawling(mob)
    }

    fn two_handed_weapon(&self, mob: &Mob) -> bool {
        matches!(
            active_item(mob),
            Some("minecraft:bow" | "minecraft:crossbow")
        ) || self.sample.loaded_crossbows.contains(&true) && mob.extra.swing_right_arm.is_none()
    }

    pub fn visible_sword(&self, mob: &Mob) -> Option<&ItemStack> {
        self.sword.as_ref().filter(|sword| {
            self.settings.show_last_used_sword
                && !sleeping(mob)
                && !mob.invisible
                && !mob.extra.spectator
                && !mob.extra.passenger
                && self
                    .hands
                    .iter()
                    .all(|stack| stack.as_ref() != Some(&sword.item))
        })
    }
}

fn swapped<T: PartialEq>(old: &[Option<T>; 2], now: &[Option<T>; 2]) -> bool {
    old[0] != old[1] && old[0] == now[1] && old[1] == now[0]
}

fn sleeping(mob: &Mob) -> bool {
    mob.extra.avatar_pose == Pose::Sleeping || mob.extra.ints[1] != 0
}

fn held(mob: &Mob, off_hand: bool) -> Option<&str> {
    if off_hand {
        mob.extra.off_hand.as_deref()
    } else {
        mob.extra.main_hand.as_deref()
    }
}

fn active_item(mob: &Mob) -> Option<&str> {
    (mob.extra.using_item > 0)
        .then(|| held(mob, mob.extra.using_off_hand))
        .flatten()
}

fn using_left(mob: &Mob) -> bool {
    mob.extra.using_off_hand != mob.main_arm_left()
}

fn is_swinging(mob: &Mob, left: bool) -> bool {
    mob.extra.swing_right_arm == Some(!left)
}

fn priority_item(item: Option<&str>) -> bool {
    matches!(item, Some("minecraft:trident" | "minecraft:spyglass"))
}

fn rotation(p: &mut Poses, limb: usize, x: f32, y: f32, z: f32) {
    let mirror = if limb % 2 == 0 { -1.0 } else { 1.0 };
    p.get(LIMBS[limb])[3..6].copy_from_slice(&[x, y * mirror, z * mirror]);
}

fn in_map_list(cfg: &Settings, mob: &Mob, runtime: &Runtime, off: bool) -> bool {
    !runtime.custom_item(off) && held(mob, off).is_some_and(|id| cfg.map_holding.contains(id))
}

fn map_arm(cfg: &Settings, mob: &Mob, runtime: &Runtime, left: bool) -> Option<bool> {
    if in_map_list(cfg, mob, runtime, false) {
        let both = mob.extra.off_hand.is_none();
        (both || left == mob.main_arm_left()).then_some(both)
    } else {
        (in_map_list(cfg, mob, runtime, true) && left != mob.main_arm_left()).then_some(false)
    }
}

fn holds_up(cfg: &Settings, mob: &Mob, input: &Sample, left: bool) -> bool {
    if cfg.hold_up_items_mode == HoldUpMode::None
        || cfg.holding_items.is_empty()
        || cfg.hold_up_only_self && !input.local
        || is_swinging(mob, left)
    {
        return false;
    }
    let item = held(mob, left != mob.main_arm_left());
    let listed = item.is_some_and(|id| cfg.holding_items.contains(id));
    match cfg.hold_up_items_mode {
        HoldUpMode::All => {
            item.is_some() && !(mob.extra.swing_right_arm.is_some() && left == mob.main_arm_left())
        }
        HoldUpMode::Config => listed,
        HoldUpMode::ConfigInverted => !listed,
        HoldUpMode::None => false,
    }
}

// Java's positive-stage crawling angles. The left arm uses a shortest-arc
// interpolation; the right arm interpolates the three model angles directly.
fn crawl_arm(p: &mut Poses, s: &PoseState, limb: usize, weight: f32) {
    let phase = (s.pos * 2.5 + if limb == 0 { 13.0 } else { 0.0 }) % 26.0;
    let polynomial = |v: f32| v * (v - 65.0);
    let target = if phase < 14.0 {
        let spread = 1.870_796_4 * polynomial(phase) / polynomial(14.0);
        [0.0, PI, if limb == 0 { PI + spread } else { PI - spread }]
    } else if phase < 24.0 {
        let progress = (phase - 14.0) / 10.0;
        [
            -0.370_796_4 * progress,
            PI,
            if limb == 0 {
                5.012_389 - 1.870_796_4 * progress
            } else {
                1.270_796_3 + 1.870_796_4 * progress
            },
        ]
    } else {
        [-0.370_796_4 * (1.0 - (phase - 24.0) / 2.0), PI, PI]
    };
    let part = p.get(LIMBS[limb]);
    for (axis, angle) in target.into_iter().enumerate() {
        let current = &mut part[3 + axis];
        let diff = angle - *current;
        *current += weight
            * if limb == 0 {
                (diff + PI).rem_euclid(TAU) - PI
            } else {
                diff
            };
    }
}

fn wrap_java(radians: f32) -> f32 {
    (radians + PI) % TAU - PI
}

fn interpolate(start: f32, end: f32, amount: f32) -> f32 {
    let a = wrap_java(start);
    let b = wrap_java(end);
    let diff = b - a;
    wrap_java(
        a + amount
            * if diff > PI {
                diff - TAU
            } else if diff < -PI {
                diff + TAU
            } else {
                diff
            },
    )
}

fn draw_angle(start: f32, end: f32, amount: f32) -> f32 {
    let diff = (wrap_java(end) - wrap_java(start) + PI) % TAU - PI;
    wrap_java(wrap_java(start) + diff * amount)
}

fn smooth(mob: &Mob, p: &mut Poses, s: &PoseState, runtime: &Runtime) {
    let cfg = &runtime.settings;
    if !cfg.enable_animation_smoothing {
        return;
    }
    let Ok(mut history) = runtime.smooth.lock() else {
        return;
    };
    let n = if cfg.disable_leg_smoothing { 2 } else { 4 };
    let elapsed = history.tick.map(|tick| mob.age.wrapping_sub(tick));
    for (part_index, part) in LIMBS[..n].iter().enumerate() {
        let mut rotation: [f32; 3] = p.get(part)[3..6].try_into().expect("three pose angles");
        rotation.iter_mut().for_each(|angle| {
            if !angle.is_finite() {
                *angle = 0.0
            }
        });
        if elapsed.is_none_or(|ticks| ticks > 1) {
            history.prior[part_index] = rotation;
            history.goal[part_index] = rotation;
            history.drawn[part_index] = rotation;
            continue;
        }
        if elapsed == Some(1) {
            history.prior[part_index] = history.drawn[part_index];
            history.goal[part_index] = std::array::from_fn(|axis| {
                interpolate(
                    rotation[axis],
                    history.drawn[part_index][axis],
                    cfg.animation_smoothing_speed,
                )
            });
        }
        history.drawn[part_index] = std::array::from_fn(|axis| {
            draw_angle(
                history.prior[part_index][axis],
                history.goal[part_index][axis],
                s.partial,
            )
        });
        p.get(part)[3..6].copy_from_slice(&history.drawn[part_index]);
    }
    history.tick = Some(mob.age);
}

pub(super) fn apply(mob: &Mob, p: &mut Poses, s: &PoseState) {
    let Some(runtime) = &mob.extra.nea else {
        return;
    };
    let cfg = &runtime.settings;
    let input = &runtime.sample;
    let falling = input.fall_speed.filter(|_| cfg.falling_animation);
    let crawling = runtime.crawling(mob);
    let glide = runtime.gliding(mob);
    let rest = runtime.resting(mob);
    let ladder = runtime.standing_on_ladder() && !input.on_ground;
    let active = active_item(mob);
    let two_handed = runtime.two_handed_weapon(mob);
    let animation_phase = (s.age * 0.6662).mcos();
    let ladder_phase = -(mob.position.y as f32 * cfg.ladder_animation_arm_speed).mcos()
        * cfg.ladder_animation_amplifier;
    let pitch = (90.0 - s.x_rot) / 180.0;
    let fly_scale = ((mob.velocity.length_squared() as f32 / 0.2).powi(3)).max(1.0);
    let fly_out = (0.150_796_4 / fly_scale).clamp(0.1, 0.25);

    if rest {
        if sleeping(mob) && cfg.freeze_arms_in_bed {
            for arm in [0, 1] {
                rotation(p, arm, 0.0, 0.0, 0.0);
            }
        }
    } else {
        for limb in 0..4 {
            let left = limb % 2 == 0;
            let swing = is_swinging(mob, left);
            let sign = if left { -1.0 } else { 1.0 };
            if limb < 2 {
                if runtime.swap > 0 && cfg.item_swap_animation {
                    rotation(
                        p,
                        limb,
                        -0.5,
                        0.2,
                        -(f32::from(runtime.swap) + 1.0 - s.partial) / 10.0,
                    );
                } else if two_handed {
                    if active == Some("minecraft:bow")
                        && cfg.bow_animation == BowAnimation::CustomV1
                    {
                        let head = *p.get("head");
                        let mirror = if using_left(mob) { -1.0 } else { 1.0 };
                        let part = p.get(LIMBS[limb]);
                        let main = left == using_left(mob);
                        part[5] += mirror * 1.5;
                        if main {
                            part[4] = mirror * (-0.1 + wrap_java(-head[3])).clamp(-1.25, 0.5);
                            part[3] = (-PI / 2.0 + mirror * wrap_java(head[4])).clamp(-2.0, 0.0);
                        } else {
                            part[4] = mirror * (0.1 + wrap_java(-head[3])).clamp(-1.05, 0.7);
                            part[3] =
                                (-PI / 2.0 + mirror * wrap_java(head[4]) + 0.8).clamp(-1.05, -0.65);
                        }
                    } else if cfg.clamp_crossbow_animations && active != Some("minecraft:bow") {
                        let arm = p.get(LIMBS[limb]);
                        arm[3] = wrap_java(arm[3]).clamp(-1.75, 0.0);
                    }
                } else if (mob.extra.blocking || priority_item(active)) && left == using_left(mob) {
                    // Shield, throwing and spyglass poses take priority in Java.
                } else if glide {
                    if cfg.tweak_elytra_animation {
                        let part = p.get(LIMBS[limb]);
                        part[3] = -sign * (s.pos * 0.6662).mcos() * 0.5 / fly_scale;
                        part[5] = sign * fly_out;
                    }
                } else if let Some(remaining) = input
                    .consume
                    .filter(|_| cfg.enable_eat_drink_animation && left == using_left(mob))
                {
                    let bob = ((remaining - s.partial + 1.0) * PI / 4.0).mcos().abs() * 0.2;
                    rotation(p, limb, -1.0 - pitch + bob, -0.3, 0.3);
                } else if cfg.hugging_animation && input.interaction == Interaction::Hug {
                    rotation(p, limb, if left { -1.0 } else { -1.5 }, -0.2, 0.3);
                } else if left == mob.main_arm_left() && runtime.pet_target(mob).is_some() {
                    let time = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                        % 20_000;
                    rotation(
                        p,
                        limb,
                        -1.0 - pitch,
                        -0.6,
                        0.3 + (time as f32 / 60.0).msin() * 0.2,
                    );
                } else if let Vehicle::Boat { paddles } = input.vehicle
                    && cfg.enable_row_boat_animation
                {
                    if !swing && let Some(phase) = paddles.map(|all| all[limb]) {
                        let t = phase[0] + (phase[1] - phase[0]) * s.partial;
                        rotation(p, limb, -1.1 - t.msin() * 0.3, 0.2, 0.3);
                    }
                } else if let Vehicle::Horse { phase, .. } = input.vehicle
                    && cfg.enable_horse_animation
                {
                    if !swing {
                        rotation(p, limb, -1.1 + (phase * 0.3).mcos() * 0.1, -0.2, 0.3);
                    }
                } else if ladder
                    && !(mob.extra.crouching
                        && mob.velocity.y == -0.0784000015258789
                        && left == mob.main_arm_left())
                {
                    rotation(
                        p,
                        limb,
                        -cfg.ladder_animation_arm_height - sign * ladder_phase,
                        -0.2,
                        0.3,
                    );
                } else if cfg.naruto_running && input.sprinting {
                    if !swing {
                        rotation(p, limb, 1.0, -0.2, 0.3);
                    }
                } else if cfg.burning_animation && input.burning {
                    if !swing {
                        rotation(
                            p,
                            limb,
                            -2.6 + sign * (mob.age as f32).msin() * 0.1,
                            -0.2,
                            -0.3,
                        );
                    }
                } else if cfg.freezing_animation && input.freezing {
                    if !swing {
                        // Sample once from the same frame seed in the body and its equipment.
                        let seed = i64::from(s.age.to_bits()) << 17
                            ^ i64::from(mob.id).wrapping_mul(0x5_DEEC_E66D)
                            ^ limb as i64 * 72_817_983;
                        let jitter = LegacyRandom::new(seed).next_float() * 0.1;
                        let (pitch, roll) = if left { (-0.6, -1.3) } else { (-0.5, -1.0) };
                        rotation(p, limb, pitch, 0.2, roll + jitter);
                    }
                } else if let Some(speed) = falling {
                    let part = p.get(LIMBS[limb]);
                    part[3] = -sign * animation_phase * speed.min(1.0);
                    part[5] = sign * 1.9 * (speed * 2.0).min(1.0);
                } else if crawling {
                    let weight = if swing {
                        0.0
                    } else {
                        mob.extra.swim.amount(s.partial)
                    };
                    crawl_arm(p, s, limb, weight);
                } else if let Some(two) = map_arm(cfg, mob, runtime, left) {
                    let (x, y) = if two {
                        (-0.7 - pitch * 0.2, -0.3 + pitch * 0.1)
                    } else {
                        (-0.5 - pitch, 0.0)
                    };
                    rotation(p, limb, x, y, 0.3);
                } else if holds_up(cfg, mob, input, left) {
                    match cfg.hold_up_target {
                        HoldUpTarget::None => rotation(
                            p,
                            limb,
                            -cfg.hold_up_item_offset - 1.0 - pitch * 0.5,
                            -0.2,
                            0.3,
                        ),
                        HoldUpTarget::Camera => {
                            let head = *p.get("head");
                            rotation(
                                p,
                                limb,
                                (-PI / 2.0 + head[3]).clamp(-2.5, 0.0),
                                (cfg.hold_up_camera_offset + head[4] * sign)
                                    .clamp(-0.2, cfg.hold_up_camera_offset.max(0.2)),
                                0.1,
                            );
                        }
                    }
                }
            } else if glide {
                if cfg.tweak_elytra_animation {
                    let part = p.get(LIMBS[limb]);
                    part[3] = sign * (s.pos * 0.6662).mcos() * 0.7 / fly_scale;
                    part[5] = sign * fly_out;
                }
            } else if let Vehicle::Horse { rears, .. } = input.vehicle
                && cfg.enable_horse_animation
                && cfg.enable_horse_leg_animation
            {
                rotation(p, limb, if rears { -0.8 } else { -0.2 }, 0.0, 0.8);
            } else if ladder {
                rotation(p, limb, -1.0 - sign * ladder_phase, -0.2, 0.3);
            } else if let Some(speed) = falling {
                let part = p.get(LIMBS[limb]);
                part[3] = sign * animation_phase * 1.4 * speed.min(1.0);
                part[5] = sign * 0.6 * speed.min(1.0);
            } else if crawling {
                let part = p.get(LIMBS[limb]);
                let target = sign * (s.pos * 2.5 / 3.0).mcos() * 0.15;
                part[3] += mob.extra.swim.amount(s.partial) * (target - part[3]);
                part[5] = sign * 0.150_796_4;
            }
        }
        if cfg.burning_animation && input.burning {
            p.get("head")[4] += (mob.age as f32).msin() * 0.1;
        }
    }
    smooth(mob, p, s, runtime);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_swap_needs_two_exchanged_different_slots() {
        assert!(swapped(&[Some("stone"), None], &[None, Some("stone")]));
        assert!(swapped(
            &[Some("stone"), Some("lantern")],
            &[Some("lantern"), Some("stone")]
        ));
        assert!(!swapped(
            &[Some("stone"), Some("stone")],
            &[Some("stone"), Some("stone")]
        ));
        assert!(!swapped(&[Some("stone"), None], &[Some("lantern"), None]));
    }

    #[test]
    fn smoothing_keeps_the_java_short_arc_and_weight() {
        assert!((interpolate(1.0, 0.0, 0.1) - 0.9).abs() < 1e-6);
        assert!((interpolate(3.0, -3.0, 0.5).abs() - PI).abs() < 1e-6);
    }
}

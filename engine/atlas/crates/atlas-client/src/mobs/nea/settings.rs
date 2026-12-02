use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

pub const FILE: &str = "config/notenoughanimations.json";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RotationLock {
    #[default]
    None,
    Fixed,
    Smooth,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HoldUpMode {
    All,
    None,
    #[default]
    Config,
    ConfigInverted,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HoldUpTarget {
    None,
    #[default]
    Camera,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BowAnimation {
    #[default]
    Vanilla,
    #[serde(rename = "CUSTOM_V1")]
    CustomV1,
}

/// The Java 1.12.5 configuration keys, including its saved item sets.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub config_version: u32,
    pub animation_smoothing_speed: f32,
    pub holding_items: BTreeSet<String>,
    pub enable_animation_smoothing: bool,
    pub enable_in_world_map_rendering: bool,
    pub enable_offhand_hiding: bool,
    pub enable_rotation_locking: bool,
    pub enable_ladder_animation: bool,
    pub ladder_animation_amplifier: f32,
    pub ladder_animation_arm_height: f32,
    pub ladder_animation_arm_speed: f32,
    pub enable_rotate_to_ladder: bool,
    pub enable_eat_drink_animation: bool,
    pub enable_row_boat_animation: bool,
    pub enable_horse_animation: bool,
    pub enable_horse_leg_animation: bool,
    pub dont_hold_items_in_bed: bool,
    pub freeze_arms_in_bed: bool,
    pub rotation_lock: RotationLock,
    #[serde(rename = "limitRotationLockToFP")]
    pub limit_rotation_lock_to_fp: bool,
    pub apply_rotation_lock_to_everyone: bool,
    pub show_last_used_sword: bool,
    pub sheath_swords: BTreeSet<String>,
    pub enable_crawling_animation: bool,
    pub hold_up_items_mode: HoldUpMode,
    pub hold_up_target: HoldUpTarget,
    pub hold_up_camera_offset: f32,
    pub hold_up_only_self: bool,
    pub hold_up_item_offset: f32,
    pub item_swap_animation: bool,
    pub tweak_elytra_animation: bool,
    pub pet_animation: bool,
    pub falling_animation: bool,
    pub freezing_animation: bool,
    pub hugging_animation: bool,
    pub naruto_running: bool,
    pub disable_leg_smoothing: bool,
    pub bow_animation: BowAnimation,
    pub custom_bow_rotation_lock: bool,
    pub clamp_crossbow_animations: bool,
    pub burning_animation: bool,
    pub hide_items_for_these_bows: BTreeSet<String>,
    pub map_holding: BTreeSet<String>,
    pub animate_lanterns: bool,
    pub lantern_items: BTreeSet<String>,
    pub max_blocking_angle: f32,
    pub max_normal_angle: f32,
}

fn items(names: &[&str]) -> BTreeSet<String> {
    names
        .iter()
        .map(|id| {
            if id.contains(':') {
                (*id).into()
            } else {
                format!("minecraft:{id}")
            }
        })
        .collect()
}

impl Default for Settings {
    fn default() -> Self {
        let mut holding_items = items(&[
            "clock",
            "compass",
            "torch",
            "lantern",
            "soul_torch",
            "soul_lantern",
            "recovery_compass",
            "copper_lantern",
            "exposed_copper_lantern",
            "waxed_copper_lantern",
            "waxed_exposed_copper_lantern",
            "waxed_oxidized_copper_lantern",
            "weathered_copper_lantern",
            "waxed_weathered_copper_lantern",
        ]);
        for wood in [
            "acacia", "bamboo", "birch", "cherry", "crimson", "dark_oak", "pale_oak", "jungle",
            "mangrove", "spruce", "warped",
        ] {
            holding_items.insert(format!("quad-mstv-mtv:{wood}_torch"));
            holding_items.insert(format!("quad-mstv-mtv:{wood}_soul_torch"));
        }
        Self {
            config_version: 10,
            animation_smoothing_speed: 0.1,
            holding_items,
            enable_animation_smoothing: true,
            enable_in_world_map_rendering: true,
            enable_offhand_hiding: true,
            enable_rotation_locking: true,
            enable_ladder_animation: true,
            ladder_animation_amplifier: 0.35,
            ladder_animation_arm_height: 1.7,
            ladder_animation_arm_speed: 2.0,
            enable_rotate_to_ladder: true,
            enable_eat_drink_animation: true,
            enable_row_boat_animation: true,
            enable_horse_animation: true,
            enable_horse_leg_animation: false,
            dont_hold_items_in_bed: true,
            freeze_arms_in_bed: true,
            rotation_lock: RotationLock::None,
            limit_rotation_lock_to_fp: true,
            apply_rotation_lock_to_everyone: false,
            show_last_used_sword: false,
            sheath_swords: items(&[
                "wooden_sword",
                "stone_sword",
                "golden_sword",
                "iron_sword",
                "diamond_sword",
                "netherite_sword",
            ]),
            enable_crawling_animation: true,
            hold_up_items_mode: HoldUpMode::Config,
            hold_up_target: HoldUpTarget::Camera,
            hold_up_camera_offset: 0.1,
            hold_up_only_self: false,
            hold_up_item_offset: 0.0,
            item_swap_animation: true,
            tweak_elytra_animation: true,
            pet_animation: true,
            falling_animation: false,
            freezing_animation: true,
            hugging_animation: false,
            naruto_running: false,
            disable_leg_smoothing: false,
            bow_animation: BowAnimation::Vanilla,
            custom_bow_rotation_lock: false,
            clamp_crossbow_animations: false,
            burning_animation: true,
            hide_items_for_these_bows: BTreeSet::new(),
            map_holding: items(&["filled_map", "antiqueatlas:antique_atlas"]),
            animate_lanterns: true,
            lantern_items: items(&[
                "waxed_copper_lantern",
                "waxed_exposed_copper_lantern",
                "soul_lantern",
                "waxed_oxidized_copper_lantern",
                "exposed_copper_lantern",
                "lantern",
                "waxed_weathered_copper_lantern",
                "weathered_copper_lantern",
                "oxidized_copper_lantern",
                "copper_lantern",
            ]),
            max_blocking_angle: 15.0,
            max_normal_angle: 50.0,
        }
    }
}

impl Settings {
    pub fn load(home: &Path) -> Self {
        let file = home.join(FILE);
        if !fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= 64 * 1024) {
            return Self::default();
        }
        let Some(mut settings) = fs::read(file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .map(Self::normalized)
        else {
            return Self::default();
        };
        if settings.upgrade() {
            let _ = settings.save(home);
        }
        settings
    }

    pub fn config_value(&self) -> Value {
        serde_json::to_value(self).expect("finite NEA settings")
    }

    pub fn default_config() -> Value {
        Self::default().config_value()
    }

    pub fn set_config(&mut self, home: &Path, mut value: Value) -> Result<(), String> {
        // The item chooser edits one boolean per registered item. Keep the original
        // Java set in the saved file, including IDs absent from this instance.
        if let Some(flags) = value.get("holdingItemChoices").and_then(Value::as_object) {
            let mut items =
                serde_json::from_value::<BTreeSet<String>>(value["holdingItems"].clone())
                    .map_err(|e| e.to_string())?;
            for (id, checked) in flags {
                if checked.as_bool() == Some(true) {
                    items.insert(id.clone());
                } else if checked.as_bool() == Some(false) {
                    items.remove(id);
                }
            }
            value["holdingItems"] = serde_json::to_value(items).map_err(|e| e.to_string())?;
        }
        let next = serde_json::from_value::<Self>(value)
            .map_err(|e| e.to_string())?
            .normalized();
        next.save(home)?;
        *self = next;
        Ok(())
    }

    fn save(&self, home: &Path) -> Result<(), String> {
        let path = home.join(FILE);
        fs::create_dir_all(home.join("config")).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let pending = path.with_extension(format!("{}.tmp", std::process::id()));
        let saved = fs::write(&pending, bytes).and_then(|()| fs::rename(&pending, path));
        if let Err(error) = saved {
            let _ = fs::remove_file(&pending);
            return Err(error.to_string());
        }
        Ok(())
    }

    fn upgrade(&mut self) -> bool {
        let version = self.config_version;
        if version > 10 {
            return false;
        }
        if version <= 3 {
            self.dont_hold_items_in_bed = true;
            self.freeze_arms_in_bed = true;
        }
        if version <= 4 {
            self.holding_items
                .extend(items(&["soul_torch", "soul_lantern"]));
        }
        if version <= 7 {
            self.holding_items
                .insert("minecraft:recovery_compass".into());
        }
        if version <= 8 {
            self.show_last_used_sword = false;
        }
        self.animation_smoothing_speed = 0.2;
        self.config_version = 11;
        true
    }

    fn normalized(mut self) -> Self {
        self.animation_smoothing_speed = self.animation_smoothing_speed.clamp(0.0, 1.0);
        self.ladder_animation_amplifier = self.ladder_animation_amplifier.clamp(0.1, 0.5);
        self.ladder_animation_arm_height = self.ladder_animation_arm_height.clamp(1.0, 3.0);
        self.ladder_animation_arm_speed = self.ladder_animation_arm_speed.clamp(1.0, 4.0);
        self.hold_up_camera_offset = self.hold_up_camera_offset.clamp(-0.3, 0.6);
        self.hold_up_item_offset = self.hold_up_item_offset.clamp(-0.5, 0.4);
        if !(0.0..=15.0).contains(&self.max_blocking_angle) {
            self.max_blocking_angle = 15.0;
        }
        if !(0.0..=50.0).contains(&self.max_normal_angle) {
            self.max_normal_angle = 50.0;
        }
        self
    }
}

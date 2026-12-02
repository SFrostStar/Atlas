//! Item Scroller 0.26.5 settings and binding names, with MaLiLib JSON compatibility.
use serde_json::{Value, json};
use std::{fs, io, path::Path};

pub(super) const FILE: &str = "config/itemscroller.json";

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Generic,
    Toggles,
    Hotkeys,
}

impl Tab {
    pub(super) const ALL: [Self; 3] = [Self::Generic, Self::Toggles, Self::Hotkeys];

    pub(super) fn group(self) -> &'static str {
        match self {
            Self::Generic => "Generic",
            Self::Toggles => "Toggles",
            Self::Hotkeys => "Hotkeys",
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Toggles => "toggles",
            Self::Hotkeys => "hotkeys",
        }
    }
    pub(super) fn options(self) -> &'static [OptionSpec] {
        match self {
            Self::Generic => GENERIC,
            Self::Toggles => TOGGLES,
            Self::Hotkeys => HOTKEYS,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum DefaultValue {
    Bool(bool),
    Number(u64, u64, u64),
    List(&'static [&'static str]),
    Sort,
    Binding(&'static str, BindingMode),
}

#[derive(Clone, Copy)]
pub(super) enum BindingMode {
    Default,
    Gui,
    Relaxed,
    RelaxedCancel,
    GuiNoOrder,
}

impl BindingMode {
    fn settings(self) -> Value {
        let extras = matches!(self, Self::Relaxed | Self::RelaxedCancel);
        let order = matches!(self, Self::Default | Self::Gui);
        let cancel = !matches!(self, Self::Relaxed);
        json!({
            "activate_on": "PRESS",
            "context": if matches!(self, Self::Default) { "INGAME" } else { "GUI" },
            "allow_empty": false,
            "allow_extra_keys": extras,
            "order_sensitive": order,
            "exclusive": false,
            "cancel": cancel,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct OptionSpec(pub &'static str, pub DefaultValue);

impl OptionSpec {
    pub(super) fn default_value(self) -> Value {
        match self.1 {
            DefaultValue::Bool(value) => json!(value),
            DefaultValue::Number(value, _, _) => json!(value),
            DefaultValue::List(value) => json!(value),
            DefaultValue::Sort => json!(SORT_METHODS[0]),
            DefaultValue::Binding(value, mode) => {
                json!({"keys": value, "settings": mode.settings()})
            }
        }
    }
    fn normalize(self, value: &Value) -> Value {
        match self.1 {
            DefaultValue::Bool(_) if value.is_boolean() => value.clone(),
            DefaultValue::Number(_, min, max) => value
                .as_u64()
                .map(|n| json!(n.clamp(min, max)))
                .unwrap_or_else(|| self.default_value()),
            DefaultValue::List(_) if value.is_array() => json!(strings(value)),
            DefaultValue::Sort
                if value
                    .as_str()
                    .is_some_and(|name| SORT_METHODS.contains(&name)) =>
            {
                value.clone()
            }
            DefaultValue::Binding(_, _) if value.is_string() => {
                let mut out = self.default_value();
                out["keys"] = json!(key_string(value.as_str().unwrap_or_default()));
                out
            }
            DefaultValue::Binding(_, _) if value.is_object() => {
                let mut out = self.default_value();
                if let Some(keys) = value["keys"].as_str() {
                    out["keys"] = json!(key_string(keys));
                }
                for key in [
                    "allow_empty",
                    "allow_extra_keys",
                    "order_sensitive",
                    "exclusive",
                    "cancel",
                ] {
                    if let Some(option) = value["settings"][key].as_bool() {
                        out["settings"][key] = json!(option);
                    }
                }
                for key in ["context", "activate_on"] {
                    if let Some(option) = value["settings"][key].as_str().filter(|v| v.len() <= 12)
                    {
                        out["settings"][key] = json!(option.to_ascii_uppercase());
                    }
                }
                out
            }
            _ => self.default_value(),
        }
    }
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|value| value.len() <= 512)
        .take(256)
        .collect()
}

fn key_string(value: &str) -> String {
    value
        .split(',')
        .map(str::trim)
        .filter(|key| !key.is_empty() && key.len() <= 32)
        .take(16)
        .map(str::to_ascii_uppercase)
        .collect::<Vec<_>>()
        .join(",")
}

#[derive(Clone)]
pub(super) struct Config(Value);

impl Default for Config {
    fn default() -> Self {
        Self::from_value(&Value::Null)
    }
}

impl Config {
    pub(super) fn load(home: &Path) -> Self {
        let file = home.join(FILE);
        let value = fs::metadata(&file)
            .ok()
            .filter(|m| m.len() <= 1024 * 1024)
            .and_then(|_| fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or(Value::Null);
        Self::from_value(&value)
    }

    fn from_value(source: &Value) -> Self {
        let mut value = json!({});
        for tab in Tab::ALL {
            let options: serde_json::Map<_, _> = tab
                .options()
                .iter()
                .map(|spec| {
                    (
                        spec.0.to_owned(),
                        spec.normalize(&source[tab.group()][spec.0]),
                    )
                })
                .collect();
            value[tab.group()] = Value::Object(options);
        }
        for key in ["guiBlacklist", "slotBlacklist"] {
            value[key] = json!(strings(&source[key]));
        }
        Self(value)
    }

    pub(super) fn save(&self, home: &Path) -> io::Result<()> {
        let file = home.join(FILE);
        fs::create_dir_all(home.join("config"))?;
        fs::write(file, serde_json::to_vec_pretty(&self.0)?)
    }

    pub(super) fn get(&self, tab: Tab, id: &str) -> &Value {
        &self.0[tab.group()][id]
    }
    pub(super) fn set(&mut self, tab: Tab, spec: OptionSpec, value: &Value) {
        self.0[tab.group()][spec.0] = spec.normalize(value);
    }
    pub(super) fn reset(&mut self, tab: Tab, spec: OptionSpec) {
        self.0[tab.group()][spec.0] = spec.default_value();
    }
    pub(super) fn general(&self, id: &str) -> bool {
        self.get(Tab::Generic, id).as_bool().unwrap_or_default()
    }
    pub(super) fn toggle(&self, id: &str) -> bool {
        self.get(Tab::Toggles, id).as_bool().unwrap_or_default()
    }
    pub(super) fn number(&self, id: &str) -> u64 {
        self.get(Tab::Generic, id).as_u64().unwrap_or_default()
    }
    pub(super) fn list(&self, id: &str) -> Vec<&str> {
        strings(self.get(Tab::Generic, id))
    }
    pub(super) fn blacklisted(&self, list: &str, aliases: &[&str]) -> bool {
        strings(&self.0[list])
            .iter()
            .any(|name| aliases.contains(name))
    }
    pub(super) fn toggle_enabled(&mut self) -> bool {
        let enabled = !self.general("modMainToggle");
        self.0["Generic"]["modMainToggle"] = json!(enabled);
        enabled
    }

    pub(super) fn chord(&self, name: &str, pressed: &[String], gui: bool) -> bool {
        let binding = self.get(Tab::Hotkeys, name);
        let settings = &binding["settings"];
        match settings["context"].as_str() {
            Some("GUI") if !gui => return false,
            Some("INGAME") if gui => return false,
            _ => {}
        }
        let keys: Vec<_> = binding["keys"]
            .as_str()
            .unwrap_or_default()
            .split(',')
            .filter(|key| !key.is_empty())
            .collect();
        if keys.is_empty() {
            return settings["allow_empty"].as_bool() == Some(true)
                && (pressed.is_empty() || settings["allow_extra_keys"].as_bool() == Some(true));
        }
        if settings["allow_extra_keys"].as_bool() != Some(true) && pressed.len() != keys.len() {
            return false;
        }
        if settings["order_sensitive"].as_bool() == Some(true) {
            let mut pressed = pressed.iter();
            keys.into_iter().all(|key| pressed.any(|held| held == key))
        } else {
            keys.into_iter()
                .all(|key| pressed.iter().any(|held| held == key))
        }
    }

    pub(super) fn fires(
        &self,
        name: &str,
        pressed_before: &[String],
        pressed_now: &[String],
        gui: bool,
    ) -> bool {
        let before = self.chord(name, pressed_before, gui);
        let now = self.chord(name, pressed_now, gui);
        match self.get(Tab::Hotkeys, name)["settings"]["activate_on"].as_str() {
            Some("RELEASE") => before && !now,
            Some("BOTH") => before != now,
            _ => now && !before,
        }
    }

    pub(super) fn rebind(&mut self, name: &str, keys: &str) {
        self.0["Hotkeys"][name]["keys"] = json!(key_string(keys));
    }
}

pub(super) const SORT_METHODS: &[&str] = &[
    "category_name",
    "category_count",
    "category_rarity",
    "category_rawid",
    "item_name",
    "item_count",
    "item_rarity",
    "item_rawid",
];
const PRIORITY: &[&str] = &[
    "minecraft:diamond_sword",
    "minecraft:diamond_pickaxe",
    "minecraft:diamond_axe",
    "minecraft:diamond_shovel",
    "minecraft:diamond_hoe",
    "minecraft:netherite_sword",
    "minecraft:netherite_pickaxe",
    "minecraft:netherite_axe",
    "minecraft:netherite_shovel",
    "minecraft:netherite_hoe",
];
const CATEGORIES: &[&str] = &[
    "building_blocks",
    "colored_blocks",
    "natural_blocks",
    "functional_blocks",
    "redstone_blocks",
    "tools_and_utilities",
    "combat",
    "food_and_drinks",
    "ingredients",
    "spawn_eggs",
    "op_blocks",
    "other",
];

const GENERIC: &[OptionSpec] = &[
    OptionSpec(
        "carpetCtrlQCraftingEnabledOnServer",
        DefaultValue::Bool(false),
    ),
    OptionSpec("clientCraftingFixOn1.12", DefaultValue::Bool(true)),
    OptionSpec("craftingRenderRecipeItems", DefaultValue::Bool(true)),
    OptionSpec("debugMessages", DefaultValue::Bool(false)),
    OptionSpec("massCraftInhibitMidUpdates", DefaultValue::Bool(true)),
    OptionSpec("massCraftInterval", DefaultValue::Number(2, 1, 60)),
    OptionSpec("massCraftIterations", DefaultValue::Number(36, 1, 256)),
    OptionSpec("massCraftSwapsOnly", DefaultValue::Bool(false)),
    OptionSpec("massCraftUseRecipeBook", DefaultValue::Bool(true)),
    OptionSpec("massCraftHold", DefaultValue::Bool(false)),
    OptionSpec("modMainToggle", DefaultValue::Bool(true)),
    OptionSpec("packetRateLimit", DefaultValue::Number(4, 1, 1024)),
    OptionSpec("rateLimitClickPackets", DefaultValue::Bool(false)),
    OptionSpec("craftingRecipesSaveToFile", DefaultValue::Bool(true)),
    OptionSpec("craftingRecipesSaveFileIsGlobal", DefaultValue::Bool(false)),
    OptionSpec("reverseScrollDirectionSingle", DefaultValue::Bool(false)),
    OptionSpec("reverseScrollDirectionStacks", DefaultValue::Bool(false)),
    OptionSpec(
        "useSlotPositionAwareScrollDirection",
        DefaultValue::Bool(false),
    ),
    OptionSpec("useRecipeCaching", DefaultValue::Bool(true)),
    OptionSpec("villagerTradeUseGlobalFavorites", DefaultValue::Bool(true)),
    OptionSpec(
        "villagerTradeListRememberScrollPosition",
        DefaultValue::Bool(true),
    ),
    OptionSpec("sortInventoryToggle", DefaultValue::Bool(false)),
    OptionSpec("sortAssumeEmptyBoxStacks", DefaultValue::Bool(false)),
    OptionSpec("sortShulkerBoxesAtEnd", DefaultValue::Bool(true)),
    OptionSpec("sortShulkerBoxesInverted", DefaultValue::Bool(false)),
    OptionSpec("sortBundlesAtEnd", DefaultValue::Bool(true)),
    OptionSpec("sortBundlesInverted", DefaultValue::Bool(false)),
    OptionSpec("sortTopPriorityInventory", DefaultValue::List(PRIORITY)),
    OptionSpec("sortBottomPriorityInventory", DefaultValue::List(&[])),
    OptionSpec("sortMethodDefault", DefaultValue::Sort),
    OptionSpec("sortCategoryOrder", DefaultValue::List(CATEGORIES)),
];

const TOGGLES: &[OptionSpec] = &[
    OptionSpec("enableCraftingFeatures", DefaultValue::Bool(true)),
    OptionSpec("enableDropkeyDropMatching", DefaultValue::Bool(true)),
    OptionSpec("enableRightClickCraftingOneStack", DefaultValue::Bool(true)),
    OptionSpec("enableScrollingEverything", DefaultValue::Bool(true)),
    OptionSpec("enableScrollingMatchingStacks", DefaultValue::Bool(true)),
    OptionSpec("enableScrollingSingle", DefaultValue::Bool(true)),
    OptionSpec("enableScrollingStacks", DefaultValue::Bool(true)),
    OptionSpec("enableScrollingStacksFallback", DefaultValue::Bool(true)),
    OptionSpec("enableScrollingVillager", DefaultValue::Bool(true)),
    OptionSpec("enableShiftDropItems", DefaultValue::Bool(true)),
    OptionSpec("enableShiftPlaceItems", DefaultValue::Bool(true)),
    OptionSpec("enableVillagerTradeFeatures", DefaultValue::Bool(true)),
];

const HOTKEYS: &[OptionSpec] = &[
    OptionSpec(
        "openConfigGui",
        DefaultValue::Binding("I,C", BindingMode::Default),
    ),
    OptionSpec(
        "toggleModOnOff",
        DefaultValue::Binding("", BindingMode::Gui),
    ),
    OptionSpec(
        "craftEverything",
        DefaultValue::Binding("LEFT_CONTROL,C", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "dropAllMatching",
        DefaultValue::Binding("LEFT_CONTROL,LEFT_SHIFT,Q", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "massCraft",
        DefaultValue::Binding("LEFT_CONTROL,LEFT_ALT,C", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "massCraftToggle",
        DefaultValue::Binding("", BindingMode::Default),
    ),
    OptionSpec(
        "moveCraftResults",
        DefaultValue::Binding("LEFT_CONTROL,M", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "recipeView",
        DefaultValue::Binding("A", BindingMode::Relaxed),
    ),
    OptionSpec(
        "slotDebug",
        DefaultValue::Binding(
            "LEFT_CONTROL,LEFT_ALT,LEFT_SHIFT,I",
            BindingMode::GuiNoOrder,
        ),
    ),
    OptionSpec(
        "storeRecipe",
        DefaultValue::Binding("BUTTON_3", BindingMode::RelaxedCancel),
    ),
    OptionSpec(
        "throwCraftResults",
        DefaultValue::Binding("LEFT_CONTROL,T", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "villagerTradeFavorites",
        DefaultValue::Binding("", BindingMode::Gui),
    ),
    OptionSpec(
        "modifierMoveEverything",
        DefaultValue::Binding("LEFT_ALT,LEFT_SHIFT", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "modifierMoveMatching",
        DefaultValue::Binding("LEFT_ALT", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "modifierMoveStack",
        DefaultValue::Binding("LEFT_SHIFT", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "modifierToggleVillagerGlobalFavorite",
        DefaultValue::Binding("LEFT_SHIFT", BindingMode::Relaxed),
    ),
    OptionSpec(
        "keyDragMoveStacks",
        DefaultValue::Binding("LEFT_SHIFT,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyDragMoveLeaveOne",
        DefaultValue::Binding("LEFT_SHIFT,BUTTON_2", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyDragMoveMatching",
        DefaultValue::Binding("LEFT_ALT,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyDragMoveOne",
        DefaultValue::Binding("LEFT_CONTROL,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyDragDropLeaveOne",
        DefaultValue::Binding("LEFT_SHIFT,Q,BUTTON_2", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyDragDropSingle",
        DefaultValue::Binding("Q,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyDragDropStacks",
        DefaultValue::Binding("LEFT_SHIFT,Q,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "keyMoveEverything",
        DefaultValue::Binding("LEFT_ALT,LEFT_SHIFT,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveDownLeaveOne",
        DefaultValue::Binding("S,BUTTON_2", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveDownMatching",
        DefaultValue::Binding("LEFT_ALT,S,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveDownSingle",
        DefaultValue::Binding("S,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveDownStacks",
        DefaultValue::Binding("LEFT_SHIFT,S,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveUpLeaveOne",
        DefaultValue::Binding("W,BUTTON_2", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveUpMatching",
        DefaultValue::Binding("LEFT_ALT,W,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveUpSingle",
        DefaultValue::Binding("W,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "wsMoveUpStacks",
        DefaultValue::Binding("LEFT_SHIFT,W,BUTTON_1", BindingMode::GuiNoOrder),
    ),
    OptionSpec(
        "sortInventory",
        DefaultValue::Binding("R", BindingMode::GuiNoOrder),
    ),
];

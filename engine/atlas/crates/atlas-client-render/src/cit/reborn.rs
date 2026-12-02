//! The pack rules and settings added by CIT Reborn 0.6.0.
use super::{Global, Properties, Rule};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::Path,
};

pub const ID: &str = "atlas-cit-reborn";
pub(crate) const INDEX: &str = ".atlas-cit-reborn.json";
pub(crate) const MAX_PROPERTIES: u64 = 1024 * 1024;
const ROOTS: [&str; 3] = ["mcpatcher", "optifine", "citresewn"];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub mute_errors: bool,
    pub mute_warns: bool,
    pub cache_ms: i32,
    pub broken_paths: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            mute_errors: false,
            mute_warns: false,
            cache_ms: 50,
            broken_paths: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Defaults {
    pub type_enchantment_scroll_multiplier: f32,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            type_enchantment_scroll_multiplier: 1.0,
        }
    }
}

fn load_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    read_limited(path, MAX_PROPERTIES)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

impl Settings {
    pub fn load(game: &Path) -> Self {
        load_json(&game.join("config/citreborn.json"))
    }

    pub fn for_profile(game: &Path) -> Option<Self> {
        let manifest: serde_json::Value = load_json(&game.join("atlas-ports.json"));
        let installed = manifest["schema"] == 1
            && manifest["installed"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(ID)));
        if !installed {
            return None;
        }
        let disabled = read_limited(&game.join("atlas-mods.txt"), MAX_PROPERTIES)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .is_some_and(|text| {
                text.lines().any(|line| {
                    line.split_once(':').is_some_and(|(key, value)| {
                        key.trim() == "mod.atlas-cit-reborn" && value.trim() == "false"
                    })
                })
            });
        (!disabled).then(|| Self::load(game))
    }

    pub(super) fn for_rendering(game: &Path) -> Option<Self> {
        // Like Reborn's optional mixin, this part only changes after a game restart.
        static BROKEN_PATHS: std::sync::OnceLock<(std::path::PathBuf, bool)> =
            std::sync::OnceLock::new();
        let mut settings = Self::for_profile(game)?;
        let (profile, allow) =
            BROKEN_PATHS.get_or_init(|| (game.to_owned(), settings.broken_paths));
        if profile == game {
            settings.broken_paths = *allow;
        }
        Some(settings)
    }
}

impl Defaults {
    pub fn load(game: &Path) -> Self {
        load_json(&game.join("config/citreborn-defaults.json"))
    }
}

pub(crate) fn read_limited(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let mut file = fs::File::open(path).ok()?.take(limit + 1);
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

// The overlay keeps the final file for each asset. Retain the pack that
// supplied a CIT so a fallback can never suppress rules from another pack.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct PackIndex {
    globals: BTreeMap<String, String>,
    #[serde(default)]
    globals_by_pack: BTreeMap<String, Vec<(String, String)>>,
    owners: BTreeMap<String, String>,
}

impl PackIndex {
    pub(crate) fn from_base(root: &Path) -> Self {
        let mut index = Self::default();
        let Ok(entries) = fs::read_dir(root.join("assets")) else {
            return index;
        };
        let mut namespaces: Vec<_> = entries.filter_map(Result::ok).collect();
        namespaces.sort_by_key(|entry| entry.file_name());
        for namespace in namespaces {
            for top in ROOTS {
                if let Some(bytes) = read_limited(
                    &namespace.path().join(top).join("cit.properties"),
                    MAX_PROPERTIES,
                ) {
                    index.add_globals("vanilla", &bytes);
                }
            }
        }
        index
    }

    pub(crate) fn add_globals(&mut self, pack: &str, bytes: &[u8]) {
        let Some(Properties { entries }) = properties(bytes) else {
            return;
        };
        self.globals.extend(entries.iter().cloned());
        self.globals_by_pack
            .entry(pack.to_owned())
            .or_default()
            .extend(entries);
    }

    pub(crate) fn set_owner(&mut self, path: &str, pack: &str) {
        self.owners.insert(path.to_owned(), pack.to_owned());
    }

    pub(crate) fn save(&self, root: &Path) -> io::Result<()> {
        if self.globals.is_empty() && self.owners.is_empty() {
            return Ok(());
        }
        let file = fs::File::create(root.join(INDEX))?;
        serde_json::to_writer(file, self).map_err(io::Error::other)
    }

    pub(super) fn load(root: &Path) -> Self {
        read_limited(&root.join(INDEX), 32 * MAX_PROPERTIES)
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| Self::from_base(root))
    }

    fn owner(&self, path: &str) -> &str {
        self.owners
            .get(path)
            .map(String::as_str)
            .unwrap_or("vanilla")
    }

    pub(super) fn glint(&self) -> Global {
        Global::parse(&Properties {
            entries: self
                .globals
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        })
    }

    pub(super) fn root_fallback(&self) -> bool {
        self.globals
            .get("root_fallback")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }
}

pub(crate) fn global_path(path: &str) -> Option<(&str, usize)> {
    let (namespace, name) = identifier(path)?;
    let (top, file) = name.split_once('/')?;
    (file == "cit.properties")
        .then(|| ROOTS.iter().position(|root| *root == top))
        .flatten()
        .map(|order| (namespace, order))
}

pub(crate) fn is_rule_path(path: &str) -> bool {
    identifier(path).is_some_and(|(_, name)| {
        name.ends_with(".properties")
            && ROOTS.iter().any(|top| {
                name.strip_prefix(top)
                    .is_some_and(|sub| sub.starts_with("/cit/"))
            })
    })
}

pub fn pack_names(root: &Path, rules: &[Rule]) -> BTreeSet<String> {
    let index = PackIndex::load(root);
    rules
        .iter()
        .map(|rule| index.owner(&rule.path).to_owned())
        .collect()
}

pub fn analyze_pack(root: &Path, rules: &[Rule], pack: &str) -> Vec<String> {
    let index = PackIndex::load(root);
    let mut types = BTreeMap::<&str, usize>::new();
    let mut conditions = BTreeSet::new();
    let mut condition_count = 0;
    for rule in rules.iter().filter(|rule| index.owner(&rule.path) == pack) {
        if let Some(props) = read_limited(&root.join(&rule.path), MAX_PROPERTIES)
            .and_then(|bytes| properties(&bytes))
        {
            for (key, _) in props.entries {
                if let Some(kind) = condition_name(property_name(&key)) {
                    conditions.insert(kind);
                    condition_count += 1;
                }
            }
        }
        let name = match rule.kind {
            super::Kind::Item => "item",
            super::Kind::Armor => "armor",
            super::Kind::Elytra => "elytra",
            super::Kind::Enchantment => "enchantment",
        };
        *types.entry(name).or_default() += 1;
    }
    if types.is_empty() {
        return vec![crate::lang::get("atlas.cit_reborn.pack_not_found")];
    }
    let mut lines = vec![crate::lang::get("atlas.cit_reborn.analyzed").replace("{pack}", pack)];
    if let Some(entries) = index.globals_by_pack.get(pack) {
        lines.push(crate::lang::get("atlas.cit_reborn.global_properties"));
        lines.extend(
            entries
                .iter()
                .map(|(key, value)| format!("  citresewn:{key} = {value}")),
        );
    }
    lines.push(crate::lang::get("atlas.cit_reborn.types"));
    lines.extend(
        types
            .into_iter()
            .map(|(name, count)| format!("  citresewn:{name} = {count}")),
    );
    if condition_count > 0 {
        lines.push(
            crate::lang::get("atlas.cit_reborn.conditions")
                .replace("{conditions}", &condition_count.to_string())
                .replace("{types}", &conditions.len().to_string()),
        );
    }
    lines
}

fn identifier(path: &str) -> Option<(&str, &str)> {
    path.strip_prefix("assets/")?.split_once('/')
}

fn properties(bytes: &[u8]) -> Option<Properties> {
    let mut result = Properties::parse_cit_reborn(&String::from_utf8_lossy(bytes))?;
    for (key, value) in &mut result.entries {
        if let Some(stripped) = key.strip_prefix("citresewn:") {
            *key = stripped.to_owned();
        }
        if key == "type"
            && let Some(stripped) = value.strip_prefix("citresewn:")
        {
            *value = stripped.to_owned();
        }
    }
    Some(result)
}

fn valid_resource(path: &str, broken_paths: bool) -> bool {
    let Some((namespace, name)) = identifier(path) else {
        return false;
    };
    let id_char = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b);
    !namespace.is_empty()
        && namespace.bytes().all(id_char)
        && name.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.ends_with([' ', '.'])
                && if broken_paths {
                    part.chars()
                        .all(|c| !c.is_control() && !r#"<>:"\\|?*"#.contains(c))
                } else {
                    part.bytes().all(id_char)
                }
        })
}

pub(super) fn load_rules(root: &Path, settings: &Settings, index: &PackIndex) -> Vec<Rule> {
    let mut matches = Vec::new();
    for path in atlas_optifine::properties_files_in(root, &ROOTS, "cit") {
        if !valid_resource(&path, settings.broken_paths) {
            if !settings.mute_warns {
                log::warn!("CIT Reborn: invalid resource path {path}");
            }
            continue;
        }
        let Some(bytes) = read_limited(&root.join(&path), MAX_PROPERTIES) else {
            continue;
        };
        let Some(mut props) = properties(&bytes) else {
            if !settings.mute_errors {
                log::warn!("CIT Reborn: invalid property in {path}");
            }
            continue;
        };
        let kind = props.get("type").unwrap_or("item");
        if let Some((key, _)) = props
            .entries
            .iter()
            .find(|(key, _)| !known_property(kind, key))
        {
            if !settings.mute_warns {
                log::warn!("CIT Reborn: unknown condition {key} in {path}");
            }
            continue;
        }
        if kind == "item" {
            // TypeItem reads all texture entries before their tile aliases.
            let mut textures = BTreeMap::new();
            for prefix in ["texture", "tile"] {
                props.entries.retain(|(key, value)| {
                    if property_name(key) == prefix {
                        textures.insert(format!("texture{}", &key[prefix.len()..]), value.clone());
                        false
                    } else {
                        true
                    }
                });
            }
            props.entries.extend(textures);
        }
        let fallback = props
            .get("cit_fallback")
            .or_else(|| props.get("citFallback"))
            .map(str::to_owned);
        let rule = Rule::parse(&path, &props, |name| {
            valid_resource(name, settings.broken_paths) && root.join(name).is_file()
        });
        if let Some(rule) = rule {
            matches.push((rule, fallback));
        } else if !settings.mute_errors {
            log::warn!("CIT Reborn: unable to read rule {path}");
        }
    }
    resolve_fallbacks(matches, index)
}

fn property_name(key: &str) -> &str {
    key.split_once('.').map_or(key, |(name, _)| name)
}

fn condition_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "weight" | "cit_weight" | "citWeight" => "weight",
        "cit_fallback" | "citFallback" => "cit_fallback",
        "items" | "matchItems" => "items",
        "damage" => "damage",
        "damageMask" | "damage_mask" => "damage_mask",
        "enchantments" | "enchantmentIDs" => "enchantments",
        "enchantmentLevels" | "enchantment_levels" => "enchantment_levels",
        "hand" => "hand",
        "stackSize" | "stack_size" | "amount" => "stack_size",
        "components" | "component" | "nbt" => "components",
        _ => return None,
    })
}

fn known_property(kind: &str, key: &str) -> bool {
    let name = property_name(key);
    matches!(name, "type" | "texture")
        || condition_name(name).is_some()
        || match kind {
            "item" => matches!(name, "model" | "tile"),
            "enchantment" => matches!(
                name,
                "layer"
                    | "speed"
                    | "rotation"
                    | "duration"
                    | "r"
                    | "g"
                    | "b"
                    | "a"
                    | "useGlint"
                    | "blur"
                    | "blend"
            ),
            _ => false,
        }
}

fn resolve_fallbacks(rules: Vec<(Rule, Option<String>)>, index: &PackIndex) -> Vec<Rule> {
    let mut removed = BTreeSet::new();
    for (rule, fallback) in &rules {
        let owner = index.owner(&rule.path);
        if let Some(fallback) = fallback {
            let (namespace, path) = fallback.split_once(':').unwrap_or(("minecraft", fallback));
            removed.insert((owner, format!("assets/{namespace}/{path}")));
        } else if index.root_fallback()
            && let Some((namespace, name)) = identifier(&rule.path)
            && let Some(rest) = name.strip_prefix("citresewn/")
        {
            for top in ["mcpatcher", "optifine"] {
                removed.insert((owner, format!("assets/{namespace}/{top}/{rest}")));
            }
        }
    }
    let mut active: Vec<_> = rules
        .into_iter()
        .map(|(rule, _)| rule)
        .filter(|rule| !removed.contains(&(index.owner(&rule.path), rule.path.clone())))
        .collect();
    // Java Identifier.compareTo compares the path before the namespace.
    fn order(path: &str) -> (&str, &str) {
        identifier(path)
            .map(|(ns, name)| (name, ns))
            .unwrap_or((path, ""))
    }
    active.sort_by(|a, b| {
        b.weight
            .cmp(&a.weight)
            .then_with(|| order(&a.path).cmp(&order(&b.path)))
    });
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallbacks_only_hide_rules_from_the_same_pack() {
        let variant = "assets/minecraft/citresewn/cit/item/stick.properties";
        let legacy = "assets/minecraft/optifine/cit/item/stick.properties";
        let other = "assets/minecraft/mcpatcher/cit/item/stick.properties";
        let make = |path| {
            Rule::parse(
                path,
                &Properties::parse("items=stick\ntexture=stick"),
                |_| true,
            )
            .unwrap()
        };

        let mut index = PackIndex::default();
        index.add_globals("main.zip", b"citresewn:root_fallback=true\nuseGlint=false");
        index.add_globals("second.zip", b"method=cycle");
        index.set_owner(variant, "main.zip");
        index.set_owner(legacy, "main.zip");
        index.set_owner(other, "second.zip");
        let rules = resolve_fallbacks(
            vec![
                (make(variant), None),
                (make(legacy), None),
                (make(other), None),
            ],
            &index,
        );
        assert_eq!(
            rules.into_iter().map(|rule| rule.path).collect::<Vec<_>>(),
            [variant, other]
        );
        assert!(!index.glint().use_glint);
    }

    #[test]
    fn an_enabled_profile_reads_reborn_tile_alias_and_cache_settings() {
        let scratch =
            std::env::temp_dir().join(format!("atlas-reborn-profile-{}", std::process::id()));
        let home = scratch.join("profile");
        let assets = scratch.join("resources");
        let cit = assets.join("assets/minecraft/optifine/cit");
        fs::create_dir_all(home.join("config")).unwrap();
        fs::create_dir_all(&cit).unwrap();
        fs::write(
            home.join("atlas-ports.json"),
            br#"{"schema":1,"installed":["atlas-cit-reborn"]}"#,
        )
        .unwrap();
        fs::write(home.join("config/citreborn.json"), br#"{"cache_ms":150}"#).unwrap();
        fs::write(
            home.join("config/citreborn-defaults.json"),
            br#"{"type_enchantment_scroll_multiplier":2.5}"#,
        )
        .unwrap();
        fs::write(
            cit.join("probe.properties"),
            b"type=citresewn:item\nitems=minecraft:stick\ntile=glowing",
        )
        .unwrap();
        fs::write(cit.join("glowing.png"), []).unwrap();

        let rules = super::super::CitRules::load_for_profile(&assets, &home);
        assert_eq!(rules.rules.len(), 1);
        assert_eq!(
            rules.rules[0].texture.as_deref(),
            Some("assets/minecraft/optifine/cit/glowing.png")
        );
        assert_eq!(rules.scroll_multiplier(), 2.5);
        assert_eq!(
            rules.lifetime(),
            Some(std::time::Duration::from_millis(150))
        );
        rules.set_reborn_cache_interval(0);
        assert_eq!(rules.lifetime(), Some(std::time::Duration::ZERO));

        fs::write(home.join("config/citreborn.json"), br#"{"enabled":false}"#).unwrap();
        assert!(super::super::CitRules::load_for_profile(&assets, &home).is_empty());
        fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn reference_properties_keep_repeated_conditions_and_line_breaks() {
        let props = properties(b"nbt.display.Name=ipattern:*rare*\nnbt.display.Name=iregex:.*stick.*\ntexture=first\\\n  # skipped\n  second").unwrap();
        assert_eq!(
            props.with_prefix("nbt.").collect::<Vec<_>>(),
            [
                ("display.Name", "ipattern:*rare*"),
                ("display.Name", "iregex:.*stick.*")
            ]
        );
        assert_eq!(props.get("texture"), Some("first\nsecond"));
        assert!(properties(b"texture without a separator").is_none());
    }

    #[test]
    fn broken_paths_relaxes_identifiers_without_allowing_path_escape() {
        assert!(!valid_resource(
            "assets/minecraft/citresewn/cit/Red Sword.png",
            false
        ));
        assert!(valid_resource(
            "assets/minecraft/citresewn/cit/Red Sword.png",
            true
        ));
        assert!(!valid_resource(
            "assets/minecraft/citresewn/cit/../Sword.png",
            true
        ));
        assert!(!valid_resource(
            "assets/minecraft/citresewn/cit/.. /Sword.png",
            true
        ));
    }
}

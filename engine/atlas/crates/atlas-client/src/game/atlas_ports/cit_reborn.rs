use super::{
    Game,
    config_model::{Category, Definition, Field, Frame, Kind},
};
use atlas_client::{
    chat::ChatSource,
    cit::reborn::{Defaults, Settings},
    lang,
    text::Text,
};
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path};

pub(super) use atlas_client::cit::reborn::ID;
pub(super) const DEFAULTS_ID: &str = "atlas-cit-reborn-defaults";

fn field(name: &str, kind: Kind) -> Field {
    let key = format!("config.citreborn.{name}");
    let mut field = Field::new(&format!("/{name}"), &format!("{key}.title"), kind);
    field.tooltip = lang::get(&format!("{key}.tooltip"))
        .lines()
        .map(str::to_owned)
        .collect();
    field
}

pub(super) fn definition(defaults: bool) -> Definition {
    let (title, fields) = if defaults {
        let key = "config.citreborn-defaults.type_enchantment_scroll_multiplier";
        let mut multiplier = Field::new(
            "/type_enchantment_scroll_multiplier",
            &format!("{key}.title"),
            Kind::Float {
                min: -f64::from(f32::MAX),
                max: f64::from(f32::MAX),
                step: 0.0,
                slider: false,
            },
        );
        multiplier.tooltip = vec![lang::get(&format!("{key}.tooltip"))];
        ("config.citreborn-defaults.title", vec![multiplier])
    } else {
        let mut defaults = Field::new(
            "/defaults",
            "config.citreborn-defaults.title",
            Kind::Action {
                action: "citreborn.defaults".into(),
                button: lang::get("config.citreborn.configure"),
            },
        );
        defaults.tooltip = vec![lang::get("config.citreborn-defaults.tooltip")];
        let mut cache = field(
            "cache_ms",
            Kind::Int {
                min: 0,
                max: 5000,
                step: 50,
                slider: true,
            },
        );
        cache.display = Some(|value| match value.as_i64().unwrap_or(50) / 50 {
            0 => lang::get("config.citreborn.cache_ms.ticks.0"),
            1 => lang::get("config.citreborn.cache_ms.ticks.1"),
            ticks => {
                lang::get("config.citreborn.cache_ms.ticks.any").replace("%s", &ticks.to_string())
            }
        });
        (
            "config.citreborn.title",
            vec![
                field("enabled", Kind::Bool),
                defaults,
                field("mute_errors", Kind::Bool),
                field("mute_warns", Kind::Bool),
                cache,
                field("broken_paths", Kind::Bool),
            ],
        )
    };
    Definition {
        title: lang::get(title),
        frame: Frame::Cloth,
        categories: vec![Category {
            label: String::new(),
            fields,
        }],
    }
}

fn save(home: &Path, name: &str, settings: &impl Serialize) -> Result<(), String> {
    let config = home.join("config");
    let file = config.join(name);
    let pending = file.with_extension(format!("{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(settings).map_err(|err| err.to_string())?;
    fs::create_dir_all(config).map_err(|err| err.to_string())?;
    let result = fs::write(&pending, bytes).and_then(|()| fs::rename(&pending, &file));
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result.map_err(|err| err.to_string())
}

impl Game<'_> {
    pub(super) fn atlas_cit_config_value(defaults: bool) -> Option<Value> {
        let home = Self::game_dir();
        if defaults {
            serde_json::to_value(Defaults::load(&home)).ok()
        } else {
            serde_json::to_value(Settings::load(&home)).ok()
        }
    }

    pub(super) fn atlas_cit_config_default(defaults: bool) -> Option<Value> {
        if defaults {
            serde_json::to_value(Defaults::default()).ok()
        } else {
            serde_json::to_value(Settings::default()).ok()
        }
    }

    pub(super) fn atlas_cit_config_apply(
        &mut self,
        defaults: bool,
        value: Value,
    ) -> Result<(), String> {
        let home = Self::game_dir();
        if defaults {
            let settings: Defaults =
                serde_json::from_value(value).map_err(|err| err.to_string())?;
            save(&home, "citreborn-defaults.json", &settings)?;
            if let Some(models) = &self.pack.item_renderer.cit {
                models
                    .rules
                    .set_reborn_scroll_multiplier(settings.type_enchantment_scroll_multiplier);
            }
            return Ok(());
        }
        let settings: Settings = serde_json::from_value(value).map_err(|err| err.to_string())?;
        let old = Settings::load(&home);
        save(&home, "citreborn.json", &settings)?;
        if old.enabled != settings.enabled && self.atlas_port_on(ID) {
            self.spawn_pack_reload(super::super::packs::ReloadKind::Selection)
                .map_err(|err| err.to_string())?;
        } else if let Some(models) = &self.pack.item_renderer.cit {
            models.rules.set_reborn_cache_interval(settings.cache_ms);
        }
        Ok(())
    }

    pub(super) fn atlas_cit_switch_page(&mut self, next: &str) -> bool {
        let Some(previous) = self.native_mod_screen().map(str::to_owned) else {
            return false;
        };
        self.native_mod_screen = Some(next.to_owned());
        if self.atlas_config_open(next) {
            return true;
        }
        self.native_mod_screen = Some(previous);
        false
    }

    pub(super) fn atlas_cit_command(&mut self, command: &str) -> bool {
        let mut words = command.trim().trim_start_matches('/').splitn(4, ' ');
        if words.next() != Some("citreborn") || !self.atlas_port_on(ID) {
            return false;
        }
        let action = words.next();
        if action == Some("config") {
            self.atlas_config_open(ID);
            return true;
        }
        let enabled = Settings::load(&Self::game_dir()).enabled;
        let lines = match action {
            None => {
                let rules = self
                    .pack
                    .item_renderer
                    .cit
                    .as_ref()
                    .map(|models| models.rules.rules.as_slice())
                    .unwrap_or_default();
                let owners = atlas_client::cit::reborn::pack_names(&self.options.resources, rules);
                let mut lines = vec![
                    "CIT Reborn v0.6.0:".into(),
                    lang::get("atlas.cit_reborn.command_registered"),
                    lang::get(if !enabled {
                        "atlas.cit_reborn.command_disabled"
                    } else if rules.is_empty() {
                        "atlas.cit_reborn.command_no_packs"
                    } else {
                        "atlas.cit_reborn.command_active"
                    }),
                ];
                if enabled && !rules.is_empty() {
                    lines.push(
                        lang::get("atlas.cit_reborn.command_loaded")
                            .replace("{rules}", &rules.len().to_string())
                            .replace("{packs}", &owners.len().to_string()),
                    );
                }
                lines
            }
            Some("analyze") if words.next() == Some("pack") => {
                if let (Some(name), Some(models)) = (words.next(), &self.pack.item_renderer.cit) {
                    let name = name.trim().trim_matches('"');
                    atlas_client::cit::reborn::analyze_pack(
                        &self.options.resources,
                        &models.rules.rules,
                        name,
                    )
                } else {
                    vec![lang::get("atlas.cit_reborn.command_no_packs")]
                }
            }
            _ => vec![lang::get("atlas.cit_reborn.command_usage")],
        };
        for line in lines {
            self.chat_line(Text::literal(&line), ChatSource::Client);
        }
        true
    }
}

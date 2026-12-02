//! Original NEA 1.12.5 settings, including its per-item hold-up choices.
use super::config_model::{Category, Definition, Field, Frame, Kind};
use atlas_client::{items::Items, lang};
use serde_json::{Map, Value};

fn field(key: &str, label: &str, kind: Kind) -> Field {
    let label = format!("text.nea.{label}");
    let mut field = Field::new(&format!("/{key}"), &label, kind);
    let tooltip = format!("{label}.tooltip");
    let text = lang::get(&tooltip);
    if text != tooltip {
        field.tooltip.push(text);
    }
    field
}

fn toggle(key: &str, label: &str) -> Field {
    field(key, label, Kind::Bool)
}

fn heading(key: &str) -> Field {
    Field::new(
        &format!("/section/{key}"),
        &format!("text.nea.line.{key}"),
        Kind::Label,
    )
}

fn range(key: &str, label: &str, min: f64, max: f64, step: f64) -> Field {
    field(
        key,
        label,
        Kind::Float {
            min,
            max,
            step,
            slider: true,
        },
    )
}

fn choice(key: &str, label: &str, options: &[&str]) -> Field {
    field(
        key,
        label,
        Kind::Enum {
            values: options.iter().map(|choice| Value::from(*choice)).collect(),
            labels: options
                .iter()
                .map(|choice| lang::get(&format!("text.nea.{label}.{choice}")))
                .collect(),
        },
    )
}

fn item_ids(items: &Items) -> impl Iterator<Item = &str> {
    let mut ids: Vec<&str> = items.registry_order.iter().map(AsRef::as_ref).collect();
    ids.sort_unstable();
    ids.into_iter()
}

pub(super) fn item_choices(mut value: Value, items: &Items) -> Value {
    let present = value["holdingItems"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let flags: Map<String, Value> = item_ids(items)
        .map(|id| {
            (
                id.into(),
                Value::Bool(present.iter().any(|item| item.as_str() == Some(id))),
            )
        })
        .collect();
    value["holdingItemChoices"] = Value::Object(flags);
    value
}

pub(super) fn definition(items: &Items) -> Definition {
    let fields = vec![
        heading("animations"),
        toggle("enableInWorldMapRendering", "enable.inworldmaprendering"),
        toggle("enableLadderAnimation", "enable.ladderanimation"),
        toggle("enableRotateToLadder", "enable.rotatetoladder"),
        range(
            "ladderAnimationAmplifier",
            "ladderAnimationAmplifier",
            0.1,
            0.5,
            0.01,
        ),
        range(
            "ladderAnimationArmHeight",
            "ladderAnimationArmHeight",
            1.0,
            3.0,
            0.1,
        ),
        range(
            "ladderAnimationArmSpeed",
            "ladderAnimationArmSpeed",
            1.0,
            4.0,
            0.1,
        ),
        toggle("enableCrawlingAnimation", "enable.crawling"),
        toggle("enableEatDrinkAnimation", "enable.eatdrinkanimation"),
        toggle("enableRowBoatAnimation", "enable.rowboatanimation"),
        toggle("enableHorseAnimation", "enable.horseanimation"),
        toggle("enableHorseLegAnimation", "enable.enableHorseLegAnimation"),
        toggle("itemSwapAnimation", "enable.itemSwapAnimation"),
        toggle("petAnimation", "enable.petAnimation"),
        toggle("freezingAnimation", "enable.freezingAnimation"),
        choice(
            "bowAnimation",
            "enable.bowAnimation",
            &["VANILLA", "CUSTOM_V1"],
        ),
        toggle("customBowRotationLock", "enable.customBowRotationLock"),
        toggle("clampCrossbowAnimations", "enable.clampCrossbowAnimations"),
        toggle("burningAnimation", "enable.burningAnimation"),
        heading("smoothing"),
        toggle("enableAnimationSmoothing", "enable.animationsmoothing"),
        toggle("disableLegSmoothing", "disableLegSmoothing"),
        range("animationSmoothingSpeed", "smoothingSpeed", 0.01, 1.0, 0.1),
        heading("rotation"),
        choice("rotationLock", "rotationlock", &["NONE", "FIXED", "SMOOTH"]),
        toggle("limitRotationLockToFP", "enable.limitRotationLockToFP"),
        toggle(
            "applyRotationLockToEveryone",
            "enable.applyRotationLockToEveryone",
        ),
        toggle("enableRotationLocking", "enable.rotationlocking"),
        heading("rotationAngle"),
        range("maxNormalAngle", "maxNormalAngle", 0.0, 50.0, 0.1),
        range("maxBlockingAngle", "maxBlockingAngle", 0.0, 15.0, 0.1),
        heading("holdup"),
        choice(
            "holdUpItemsMode",
            "holdUpItemsMode",
            &["ALL", "NONE", "CONFIG", "CONFIG_INVERTED"],
        ),
        range("holdUpItemOffset", "holdUpItemOffset", -0.5, 0.4, 0.1),
        choice("holdUpTarget", "holdUpTarget", &["NONE", "CAMERA"]),
        range("holdUpCameraOffset", "holdUpCameraOffset", -0.3, 0.6, 0.1),
        toggle("holdUpOnlySelf", "enable.holdUpOnlySelf"),
        heading("fixes"),
        toggle("tweakElytraAnimation", "enable.tweakElytraAnimation"),
        toggle("dontHoldItemsInBed", "enable.dontholditemsinbed"),
        toggle("freezeArmsInBed", "enable.freezearmsinbed"),
        toggle("enableOffhandHiding", "enable.offhandhiding"),
        heading("fun"),
        toggle("narutoRunning", "enable.narutoRunning"),
        toggle("huggingAnimation", "enable.huggingAnimation"),
        heading("legacy"),
        toggle("fallingAnimation", "enable.fallingAnimation"),
        toggle("showLastUsedSword", "enable.showlastusedsword"),
    ];
    let items = item_ids(items)
        .map(|id| {
            let key = id.replace(':', ".").replace('/', ".");
            let item_key = format!("item.{key}");
            let name = lang::get(&item_key);
            let label = if name == item_key {
                let block = format!("block.{key}");
                let name = lang::get(&block);
                if name == block { id.into() } else { name }
            } else {
                name
            };
            let mut choice = Field::new(
                &format!(
                    "/holdingItemChoices/{}",
                    id.replace('~', "~0").replace('/', "~1")
                ),
                id,
                Kind::Bool,
            );
            choice.label = label;
            choice.tooltip.push(id.into());
            choice
        })
        .collect();
    Definition {
        title: lang::get("text.nea.title"),
        frame: Frame::Cloth,
        categories: vec![
            Category {
                label: lang::get("text.nea.tab.settings"),
                fields,
            },
            Category {
                label: lang::get("text.nea.tab.holdup"),
                fields: items,
            },
        ],
    }
}

//! Chat Patches 8.0-alpha.8's YACL categories and controls.
use super::config_model::{Category, Definition, Field, Frame, Kind};
use atlas_client::lang;

fn setting(name: &str) -> Field {
    let kind = if name.ends_with("Color") {
        Kind::Color { alpha: false }
    } else if name.ends_with("Date") || name.ends_with("Format") {
        Kind::Text
    } else {
        let limits = match name {
            "compactDistance" => Some((0, 25, 1)),
            "chatMaxMessages" => Some((1, 32767, 16)),
            "chatWidth" => Some((0, 1920, 1)),
            "chatHeight" => Some((0, 1080, 1)),
            "chatShift" => Some((0, 100, 1)),
            "chatlogSaveInterval" => Some((0, 180, 5)),
            _ => None,
        };
        limits.map_or(Kind::Bool, |(min, max, step)| Kind::Int {
            min,
            max,
            step,
            slider: true,
        })
    };
    let mut field = Field::new(
        &format!("/{name}"),
        &format!("text.chatpatches.{name}"),
        kind,
    );
    field.tooltip = vec![lang::get(&format!("text.chatpatches.desc.{name}"))];
    field
}
fn settings(names: &[&str]) -> Vec<Field> {
    names.iter().map(|name| setting(name)).collect()
}
fn group(name: &str, fields: Vec<Field>) -> Field {
    Field::new(
        &format!("chatpatches.group.{name}"),
        &format!("text.chatpatches.category.{name}"),
        Kind::Group { fields },
    )
}
fn category(name: &str, fields: Vec<Field>) -> Category {
    Category {
        label: lang::get(&format!("text.chatpatches.category.{name}")),
        fields,
    }
}
fn action(name: &str, operation: &str) -> Field {
    let label = format!("text.chatpatches.{name}");
    let mut field = Field::new(
        &format!("chatpatches.action.{operation}"),
        &label,
        Kind::Action {
            action: format!("chatpatches.{operation}"),
            button: lang::get(&label),
        },
    );
    let tooltip = lang::get(&format!("text.chatpatches.desc.{name}"));
    if tooltip != format!("text.chatpatches.desc.{name}") {
        field.tooltip.push(tooltip);
    }
    field
}

pub(super) fn definition() -> Definition {
    Definition {
        title: lang::get("text.chatpatches.title"),
        frame: Frame::Yacl,
        categories: vec![
            category(
                "message",
                vec![
                    group(
                        "time",
                        settings(&[
                            "time",
                            "timeSystemMessages",
                            "timeDate",
                            "timeFormat",
                            "timeColor",
                        ]),
                    ),
                    group(
                        "hover",
                        settings(&["hover", "hoverDate", "hoverFormat", "hoverColor"]),
                    ),
                    group(
                        "counter",
                        settings(&[
                            "counter",
                            "counterFormat",
                            "counterColor",
                            "counterCheckStyle",
                        ]),
                    ),
                    group("compact", settings(&["compactChat", "compactDistance"])),
                ],
            ),
            category(
                "boundary",
                settings(&["boundary", "boundaryFormat", "boundaryColor"]),
            ),
            category(
                "chatlog",
                [
                    settings(&["chatlog", "chatlogSaveInterval"]),
                    vec![group(
                        "chatlog.actions",
                        [
                            ("chatlogClear", "clear"),
                            ("chatlogClearHistory", "clearHistory"),
                            ("chatlogClearMessages", "clearMessages"),
                            ("chatlogLoad", "load"),
                            ("chatlogSave", "save"),
                            ("chatlogBackup", "backup"),
                            ("chatlogOpenFolder", "openFolder"),
                        ]
                        .into_iter()
                        .map(|(name, op)| action(name, op))
                        .collect(),
                    )],
                ]
                .concat(),
            ),
            category(
                "chat",
                [
                    settings(&[
                        "chatHidePacket",
                        "chatWidth",
                        "chatHeight",
                        "chatMaxMessages",
                        "chatShift",
                        "dynamicChatShift",
                        "messageDrafting",
                        "onlyInvasiveDrafting",
                        "vanillaClearing",
                    ]),
                    vec![
                        group("name", settings(&["name", "nameFormat", "nameColor"])),
                        group(
                            "context",
                            settings(&[
                                "contextMenu",
                                "contextReplyFormat",
                                "contextOutlineColor",
                                "contextDeletionWarning",
                            ]),
                        ),
                        group(
                            "search",
                            settings(&["search", "searchDrafting", "searchPrefix"]),
                        ),
                    ],
                ]
                .concat(),
            ),
            category(
                "help",
                vec![
                    action("help.reloadConfig", "reloadConfig"),
                    setting("logMessageStructures"),
                ],
            ),
        ],
    }
}

use super::{ChatPatchConfig, ChatSource, Message};
use crate::text::{ClickEvent, Style, Text};
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

pub(super) fn decorate(format: &str, value: &str, color: u32) -> Text {
    let mut coded = String::new();
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '$' => coded.push_str(value),
            '\\' if chars.peek() == Some(&'&') => coded.push(chars.next().unwrap()),
            '&' if chars
                .peek()
                .is_some_and(|c| "0123456789abcdefklmnor".contains(c.to_ascii_lowercase())) =>
            {
                coded.push('\u{a7}');
                coded.push(chars.next().unwrap());
            }
            _ => coded.push(ch),
        }
    }
    Text::legacy(&coded).with_style(&Style::color(color))
}

pub(super) fn date(pattern: &str, value: DateTime<Local>) -> Option<String> {
    let mut output = String::new();
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    while let Some(ch) = chars.next() {
        if ch == '\'' {
            if chars.peek() == Some(&'\'') {
                output.push(chars.next()?);
            } else {
                quoted = !quoted;
            }
            continue;
        }
        if quoted || !ch.is_ascii_alphabetic() {
            output.push(ch);
            continue;
        }
        let mut count = 1;
        while chars.peek() == Some(&ch) {
            chars.next();
            count += 1;
        }
        let year = if ch == 'Y' {
            value.iso_week().year()
        } else {
            value.year()
        };
        let number = match ch {
            'G' => {
                output.push_str(if value.year() >= 1 { "AD" } else { "BC" });
                continue;
            }
            'y' | 'Y' => {
                if count == 2 {
                    year.rem_euclid(100)
                } else {
                    year
                }
            }
            'M' | 'L' if count >= 3 => {
                output.push_str(
                    &value
                        .format(if count >= 4 { "%B" } else { "%b" })
                        .to_string(),
                );
                continue;
            }
            'M' | 'L' => value.month() as i32,
            'w' => value.iso_week().week() as i32,
            'W' | 'F' => 1 + (value.day() as i32 - 1) / 7,
            'D' => value.ordinal() as i32,
            'd' => value.day() as i32,
            'u' => value.weekday().number_from_monday() as i32,
            'H' => value.hour() as i32,
            'k' => {
                if value.hour() == 0 {
                    24
                } else {
                    value.hour() as i32
                }
            }
            'K' => (value.hour() % 12) as i32,
            'h' => value.hour12().1 as i32,
            'm' => value.minute() as i32,
            's' => value.second() as i32,
            'S' => value.timestamp_subsec_millis() as i32,
            'E' | 'a' | 'z' | 'Z' | 'X' => {
                let format = match ch {
                    'E' if count >= 4 => "%A",
                    'E' => "%a",
                    'a' => "%p",
                    'z' => "%Z",
                    'Z' | 'X' if count == 2 => "%z",
                    'Z' => "%z",
                    'X' if count == 1 => "%z",
                    'X' if count == 3 => "%:z",
                    _ => return None,
                };
                if ch == 'X' && value.offset().local_minus_utc() == 0 {
                    output.push('Z');
                } else {
                    let offset = value.format(format).to_string();
                    output.push_str(if ch == 'X' && count == 1 {
                        &offset[..3]
                    } else {
                        &offset
                    });
                }
                continue;
            }
            _ => return None,
        };
        output.push_str(&format!("{number:0count$}"));
    }
    (!quoted).then_some(output)
}

/// The Java duplicate comparison lowercases text but ignores click, hover and
/// insertion data. These often differ between otherwise identical messages.
pub(super) fn same_style(a: &Text, b: &Text) -> bool {
    fn visual(style: &Style) -> Style {
        let mut style = style.clone();
        style.click = None;
        style.hover = None;
        style.hover_item = None;
        style.hover_entity = None;
        style.insertion = None;
        style
    }
    a.spans.len() == b.spans.len()
        && a.spans.iter().zip(&b.spans).all(|(left, right)| {
            left.text.to_lowercase() == right.text.to_lowercase()
                && visual(&left.style) == visual(&right.style)
        })
}
pub(super) fn player_name(body: &Text) -> Option<(String, usize, usize)> {
    let plain = body.plain();
    let (prefix, rest) = plain.split_once('<')?;
    let team = prefix.strip_prefix("-> ").unwrap_or(prefix);
    if !prefix.is_empty() && !(team.starts_with('[') && team.ends_with("] ")) {
        return None;
    }
    let (name, content) = rest.split_once('>')?;
    if name.is_empty()
        || name.len() > 16
        || !name
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
        || !content.starts_with(|ch: char| ch.is_ascii_whitespace())
        || content.len() < 2
    {
        return None;
    }
    let prefix = prefix.chars().count();
    Some((name.to_owned(), prefix, prefix + name.len() + 3))
}

fn sender(config: &ChatPatchConfig, message: &Message) -> Text {
    let body = &message.content;
    if message.source == ChatSource::Player
        && config.name
        && let Some((name, prefix, skip)) = player_name(body)
    {
        let mut header = decorate(&config.name_format, &name, config.name_color).append(" ");
        if let Some((_, style)) = body.chars().nth(prefix + 1) {
            header = header.with_style(style);
        }
        return body
            .slice(0, prefix)
            .append(header)
            .append(body.slice(skip, body.chars().count()));
    }
    body.clone()
}
fn timestamp(config: &ChatPatchConfig, message: &Message) -> Text {
    let Some(when) = Local.timestamp_millis_opt(message.patches.when).single() else {
        return Text::empty();
    };
    let hover = config.hover.then(|| {
        let value =
            date(&config.hover_date, when).unwrap_or_else(|| when.format("%m/%d/%Y").to_string());
        decorate(&config.hover_format, &value, config.hover_color)
    });
    let style = Style {
        insertion: Some(message.patches.when.to_string()),
        hover: hover.clone().map(Box::new),
        click: hover
            .as_ref()
            .map(|value| ClickEvent::CopyToClipboard(value.plain())),
        ..Style::default()
    };
    let time =
        if config.time && (config.time_system_messages || message.source == ChatSource::Player) {
            let value = date(&config.time_date, when)
                .unwrap_or_else(|| when.format("%H:%M:%S").to_string());
            decorate(&config.time_format, &value, config.time_color).append(" ")
        } else {
            Text::empty()
        };
    time.with_style(&style)
}
pub(super) fn parts(config: &ChatPatchConfig, message: &Message) -> [Text; 3] {
    if let Some(parts) = &message.patches.parts {
        return (**parts).clone();
    }
    if message.patches.boundary {
        return [Text::empty(), message.content.clone(), Text::empty()];
    }
    let counter = if config.counter && message.repeats > 1 {
        Text::literal(" ").append(decorate(
            &config.counter_format,
            &message.repeats.to_string(),
            config.counter_color,
        ))
    } else {
        Text::empty()
    };
    [timestamp(config, message), sender(config, message), counter]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;

    #[test]
    fn player_format_preserves_the_team_prefix_and_message_styles() {
        let team = Text::colored("-> [Синие] ", 0x2345ff);
        let message = Message {
            content: team
                .append("<Alex> ")
                .append(Text::colored("hello", 0xffcc33)),
            source: ChatSource::Player,
            added: 0,
            time: (0, 0),
            repeats: 1,
            wrapped: 0,
            tag: None,
            signature: None,
            patches: Default::default(),
        };
        let config = ChatPatchConfig {
            name: true,
            name_format: "$:".into(),
            ..ChatPatchConfig::default()
        };
        let formatted = sender(&config, &message);
        assert_eq!(formatted.plain(), "-> [Синие] Alex: hello");
        assert_eq!(formatted.spans[0].style.color, Some(0x2345ff));
        assert_eq!(formatted.spans.last().unwrap().style.color, Some(0xffcc33));
    }

    #[test]
    fn reference_defaults_format_time_date_and_counter() {
        let settings = ChatPatchConfig::default();
        let when = Local
            .with_ymd_and_hms(2026, 11, 20, 19, 6, 1)
            .single()
            .unwrap();
        assert_eq!(date(&settings.time_date, when).as_deref(), Some("19:06:01"));
        assert_eq!(
            date(&settings.hover_date, when).as_deref(),
            Some("11/20/2026")
        );
        let counter = decorate(&settings.counter_format, "4", settings.counter_color);
        assert_eq!(counter.plain(), "(x4)");
        assert_eq!(
            counter.chars().find(|(ch, _)| *ch == '4').unwrap().1.color,
            Some(text::YELLOW)
        );
    }
}

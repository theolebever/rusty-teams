//! Microsoft Fluent icons with the existing presence glyphs. `sym` returns a
//! glyph sized in points; tint it with `.color()`.

#![allow(dead_code)] // the views that draw these land after this module

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::*;

const SOURCES: &[(&str, &str)] = &[
    ("mic", include_str!("../../app/assets/symbols/mic.svg")),
    (
        "mic_off",
        include_str!("../../app/assets/symbols/mic_off.svg"),
    ),
    ("share", include_str!("../../app/assets/symbols/share.svg")),
    (
        "videocam_off",
        include_str!("../../app/assets/symbols/videocam_off.svg"),
    ),
    (
        "grid_view",
        include_str!("../../app/assets/symbols/grid_view.svg"),
    ),
    (
        "back_hand",
        include_str!("../../app/assets/symbols/back_hand.svg"),
    ),
    ("add", include_str!("../assets/fluent/add.svg")),
    (
        "alternate_email",
        include_str!("../assets/fluent/alternate_email.svg"),
    ),
    (
        "attach_file",
        include_str!("../assets/fluent/attach_file.svg"),
    ),
    (
        "auto_fix_high",
        include_str!("../assets/fluent/auto_fix_high.svg"),
    ),
    ("bookmark", include_str!("../assets/fluent/bookmark.svg")),
    (
        "calendar_month",
        include_str!("../assets/fluent/calendar_month.svg"),
    ),
    ("call", include_str!("../assets/fluent/call.svg")),
    (
        "chat_bubble",
        include_str!("../assets/fluent/chat_bubble.svg"),
    ),
    (
        "chat_bubble_fill",
        include_str!("../assets/fluent/chat_bubble_fill.svg"),
    ),
    ("check", include_str!("../assets/fluent/check.svg")),
    ("close", include_str!("../assets/fluent/close.svg")),
    ("done_all", include_str!("../assets/fluent/done_all.svg")),
    ("drafts", include_str!("../assets/fluent/drafts.svg")),
    ("edit", include_str!("../assets/fluent/edit.svg")),
    ("favorite", include_str!("../assets/fluent/favorite.svg")),
    (
        "filter_alt",
        include_str!("../assets/fluent/filter_alt.svg"),
    ),
    ("group", include_str!("../assets/fluent/group.svg")),
    (
        "group_fill",
        include_str!("../assets/fluent/group_fill.svg"),
    ),
    ("keep", include_str!("../assets/fluent/keep.svg")),
    (
        "keyboard_arrow_down",
        include_str!("../assets/fluent/keyboard_arrow_down.svg"),
    ),
    (
        "keyboard_arrow_left",
        include_str!("../../app/assets/symbols/keyboard_arrow_left.svg"),
    ),
    (
        "keyboard_arrow_right",
        include_str!("../assets/fluent/keyboard_arrow_right.svg"),
    ),
    (
        "delete",
        include_str!("../../app/assets/symbols/delete.svg"),
    ),
    (
        "folder",
        include_str!("../../app/assets/symbols/folder.svg"),
    ),
    ("link", include_str!("../../app/assets/symbols/link.svg")),
    (
        "location_on",
        include_str!("../../app/assets/symbols/location_on.svg"),
    ),
    ("lock", include_str!("../../app/assets/symbols/lock.svg")),
    ("mood", include_str!("../assets/fluent/mood.svg")),
    (
        "more_horiz",
        include_str!("../assets/fluent/more_horiz.svg"),
    ),
    (
        "notifications",
        include_str!("../assets/fluent/notifications.svg"),
    ),
    (
        "notifications_off",
        include_str!("../assets/fluent/notifications_off.svg"),
    ),
    (
        "notification_important_fill",
        include_str!("../../app/assets/symbols/notification_important_fill.svg"),
    ),
    (
        "meeting_live",
        include_str!("../../app/assets/symbols/meeting_live.svg"),
    ),
    ("tag", include_str!("../../app/assets/symbols/tag.svg")),
    (
        "person_add",
        include_str!("../assets/fluent/person_add.svg"),
    ),
    (
        "priority_high",
        include_str!("../../app/assets/symbols/priority_high.svg"),
    ),
    ("reply", include_str!("../assets/fluent/reply.svg")),
    (
        "right_panel_open",
        include_str!("../assets/fluent/right_panel_open.svg"),
    ),
    ("schedule", include_str!("../assets/fluent/schedule.svg")),
    ("search", include_str!("../assets/fluent/search.svg")),
    ("send", include_str!("../assets/fluent/send.svg")),
    ("settings", include_str!("../assets/fluent/settings.svg")),
    ("smart_toy", include_str!("../assets/fluent/smart_toy.svg")),
    ("star", include_str!("../assets/fluent/star.svg")),
    (
        "status_available",
        include_str!("../../app/assets/symbols/status_available.svg"),
    ),
    (
        "status_away",
        include_str!("../../app/assets/symbols/status_away.svg"),
    ),
    (
        "status_dnd",
        include_str!("../../app/assets/symbols/status_dnd.svg"),
    ),
    (
        "status_dot",
        include_str!("../../app/assets/symbols/status_dot.svg"),
    ),
    (
        "status_offline",
        include_str!("../../app/assets/symbols/status_offline.svg"),
    ),
    (
        "text_format",
        include_str!("../assets/fluent/text_format.svg"),
    ),
    ("thumb_up", include_str!("../assets/fluent/thumb_up.svg")),
    ("videocam", include_str!("../assets/fluent/videocam.svg")),
];

static ICONS: OnceLock<HashMap<&'static str, Icon>> = OnceLock::new();

/// A glyph for the Material Symbol `name`, `size` points square. Panics on a name not in `SOURCES`.
pub fn sym(name: &str, size: f32) -> El {
    rune::icon(lookup(name), size)
}

fn lookup(name: &str) -> &'static Icon {
    ICONS
        .get_or_init(|| {
            SOURCES
                .iter()
                .map(|&(name, svg)| (name, build(name, svg)))
                .collect()
        })
        .get(name)
        .unwrap_or_else(|| panic!("no symbol named {name:?}"))
}

/// The SVG's own viewBox is moved to start at the origin, so the body draws inside `0..view`.
/// Material files use `0 -960 960 960`; the status dots use `0 0 24 24`.
fn build(name: &'static str, svg: &'static str) -> Icon {
    let view_box = svg
        .split("viewBox=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("symbol has a viewBox");
    let [min_x, min_y, view, _]: [f32; 4] = view_box
        .split_whitespace()
        .map(|number| number.parse().expect("viewBox numbers"))
        .collect::<Vec<f32>>()
        .try_into()
        .expect("viewBox has four numbers");
    // `0.0 - x` rather than `-x`, which would print "-0" for a viewBox starting at zero.
    // Fluent's source color must inherit Rune's tint in dark and high-contrast themes.
    let svg = svg
        .replace(" fill=\"#212121\"", "")
        .replace(" fill=\"none\"", "");
    let body = format!(
        "<g transform=\"translate({} {})\">{svg}</g>",
        0.0 - min_x,
        0.0 - min_y
    );
    Icon {
        name,
        view,
        body: Box::leak(body.into_boxed_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sym_returns_an_element_for_every_listed_name() {
        for (name, _) in SOURCES {
            let _ = sym(name, 16.0);
        }
    }

    #[test]
    fn fluent_viewbox_is_kept_at_the_origin() {
        let icon = lookup("search");
        assert_eq!(icon.view, 24.0);
        assert!(icon.body.starts_with("<g transform=\"translate(0 0)\">"));
        assert!(
            !icon.body.contains("#212121"),
            "icons must inherit the theme color"
        );
    }

    // Buttons call these names, so a missing SOURCES entry would panic the UI.
    #[test]
    fn sym_accepts_names_used_by_buttons() {
        let _ = sym("keyboard_arrow_left", 16.0);
        let _ = sym("folder", 16.0);
        let _ = sym("lock", 16.0);
        let _ = sym("priority_high", 16.0);
    }

    #[test]
    fn button_symbols_use_their_svg_at_the_origin() {
        let expected: &[(&'static str, &'static str)] = &[
            (
                "keyboard_arrow_left",
                include_str!("../../app/assets/symbols/keyboard_arrow_left.svg"),
            ),
            (
                "folder",
                include_str!("../../app/assets/symbols/folder.svg"),
            ),
            ("lock", include_str!("../../app/assets/symbols/lock.svg")),
            (
                "priority_high",
                include_str!("../../app/assets/symbols/priority_high.svg"),
            ),
        ];
        for &(name, svg) in expected {
            let icon = lookup(name);
            assert_eq!(icon.view, 960.0, "{name}");
            assert!(
                icon.body.starts_with("<g transform=\"translate(0 960)\">"),
                "{name}"
            );
            assert!(
                !icon.body.contains(" fill="),
                "{name} must inherit the theme color"
            );
            assert_eq!(
                icon.body,
                build(name, svg).body,
                "{name} must use its own SVG"
            );
        }
    }
}

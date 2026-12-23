//! The chat list pane: header, search, filter chips, Quick views and the chat sections. The
//! sections, their rows and every action on them come from the shared `AppState`
//! (`state::sidebar_model`, `chat_filter`), as in the GPUI sidebar
//! (`crates/app/src/views/sidebar.rs`); this file only draws them and routes input.

use std::borrow::Cow;
use std::rc::Rc;

use crate::ui::text;
use app_backend::schemes::active_palette;
use app_backend::ui_locale::{tr, tr_with};
use app_base::read_state::Unread;
use rune::*;
use state::app_state::AppState;
use state::host::Host;
use state::sidebar_model::{
    ChatItem, NameWeight, Preview, Section, SectionInput, SectionKind, SectionMenuTarget,
    build_sections, chat_name_style, drop_target, empty_folder_hint, preview_text,
    section_menu_targets,
};
use store::MessageImportance;
use teams_core::ChatSection;

use crate::icons::sym;
use crate::types::Actions;
use crate::ui::{UiState, open_chat, ts};

const HEADER_H: f32 = 52.0;
const CHAT_ROW_H: f32 = 54.0;
const COMPACT_ROW_H: f32 = 32.0;
const SECTION_H: f32 = 30.0;
const CHIP_H: f32 = 24.0;
const ICON_BUTTON: f32 = 32.0;
const AVATAR: f32 = 36.0;
const COMPACT_AVATAR: f32 = 20.0;
/// A press that travels this far is a drag, not a click (Rune's own click slop).
const DRAG_SLOP: f32 = 4.0;

pub(crate) const TEAMS: &str = "teams";
const QUICK_VIEWS: &str = "quick-views";
const QUICK: [(state::app_state::QuickView, &str, &str); 3] = [
    (
        state::app_state::QuickView::Mentions,
        "mentions",
        "alternate_email",
    ),
    (state::app_state::QuickView::Drafts, "drafts", "drafts"),
    (state::app_state::QuickView::Saved, "saved", "bookmark"),
];

/// What the name dialog of a section does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionDialog {
    New,
    Rename { folder_id: String },
    Delete { folder_id: String, name: String },
}

/// The chip toggles, open menus and dialogs. Lives on `UiState` between frames.
#[derive(Default)]
pub struct ChatListState {
    pub team_details: std::collections::HashMap<String, crate::types::TeamDetails>,
    pub channel_details: std::collections::HashMap<String, crate::types::ChannelDetails>,
    pub team_menu: crate::team_menu::State,
    pub copy_link: Option<String>,
    pub folders: Vec<teams_core::ChatFolder>,
    pub more: bool,
    customize: bool,
    pub filter_open: bool,
    pub filter: TextEdit,
    pub quick_view: Option<crate::quick_views::QuickView>,
    pub saved: Option<Result<Vec<teams_core::SavedMessage>, String>>,
    pub filters: Vec<Pill>,
    /// A section header's menu, at the pointer.
    pub section_menu: Option<(SectionMenuTarget, f32, f32)>,
    pub section_dialog: Option<SectionDialog>,
    pub section_name: TextEdit,
    /// The chat being dragged onto a section or another chat.
    pub dragging: Option<String>,
    /// Context menu, new-chat and members panels (`chat_menu.rs`).
    pub manage: crate::chat_menu::Manage,
    /// The Teams list (`view_channels.rs`).
    pub channels: crate::view_channels::State,
}

pub use state::chat_filter::ChatFilterPill as Pill;
use state::chat_filter::{self, ChatFilter};

fn pill_key(pill: Pill) -> &'static str {
    match pill {
        Pill::Unread => "unread",
        Pill::Chats => "chats",
        Pill::Channels => "channels",
        Pill::Meetings => "meetings",
        Pill::Mentions => "mentions",
        Pill::Muted => "muted",
    }
}

/// The Channels chip exists only in the combined view, so it filters nothing elsewhere.
fn current_filter<A: Actions>(s: &UiState<A>) -> ChatFilter {
    let combined = combined(s);
    ChatFilter {
        text: s.chatlist.filter.text.clone(),
        pills: s
            .chatlist
            .filters
            .iter()
            .copied()
            .filter(|pill| combined || *pill != Pill::Channels)
            .collect(),
    }
}

/// Turns a filter chip on or off; a chip whose opposite is on stays off.
pub(crate) fn toggle_filter<A: Actions>(s: &mut UiState<A>, pill: Pill) {
    let mut filter = current_filter(s);
    filter.toggle(pill);
    s.chatlist.filters = filter.pills;
}

pub(crate) fn open_filter<A: Actions>(s: &mut UiState<A>, tx: &mut Tx) {
    s.chatlist.filter_open = true;
    tx.focus("chat-filter-input", false);
}

/// Runs an `AppState` action; nothing while no state is hosted.
pub(crate) fn update<A: Actions>(s: &mut UiState<A>, f: impl FnOnce(&mut AppState, &mut dyn Host)) {
    if let Some(app) = s.app.as_mut() {
        app.update(f);
    }
}

pub(crate) fn app<A: Actions>(s: &UiState<A>) -> Option<&AppState> {
    s.app.as_ref().map(|app| &app.state)
}

/// The account's "show chats and channels together" setting.
pub(crate) fn combined<A: Actions>(s: &UiState<A>) -> bool {
    app(s).is_some_and(AppState::combined_chat_view)
}

fn previews_on(app: &AppState) -> bool {
    app.directory
        .section_settings
        .enabled(ChatSection::MessagePreviews)
}

/// The chat sections the list shows, after the chips and the filter text, as GPUI builds them.
pub(crate) fn sections<A: Actions>(s: &UiState<A>) -> Vec<Section> {
    let Some(app) = app(s) else {
        return Vec::new();
    };
    let input = SectionInput {
        chats: &app.sidebar.chats,
        teams: &app.sidebar.teams,
        directory: &app.directory,
        collapsed: &app.collapsed,
        expanded_lists: &app.expanded_lists,
        typing: &app.typing,
        now: chrono::Utc::now(),
        offset: app_base::format::Zone::Local,
    };
    let filter = current_filter(s);
    if !filter.is_active() {
        return build_sections(&input);
    }
    let mentioned = if filter.has(Pill::Mentions) {
        let feed = state::activity::server::feed_of(&s.screens.activity, 0);
        chat_filter::mentioned_conversations(feed.unread_entries())
    } else {
        Default::default()
    };
    chat_filter::filtered_sections(&input, &filter, &mentioned, s.selected.as_deref())
}

fn filter_field<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    s.chatlist.filter_open.then(|| {
        row()
            .w_full()
            .px(16.0)
            .pb(8.0)
            .gap(6.0)
            .center_y()
            .child(
                text_input(&s.chatlist.filter, ts(13.0, 400.0))
                    .key("chat-filter-input")
                    .label(chat_filter::filter_placeholder())
                    .placeholder(
                        chat_filter::filter_placeholder(),
                        tone(active_palette().text_muted),
                    )
                    .color(tone(active_palette().foreground))
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut UiState<A>| &mut s.chatlist.filter),
            )
            .child(
                row()
                    .key("chat-filter-clear")
                    .size(24.0, 24.0)
                    .center()
                    .label(chat_filter::filter_clear_text())
                    .on_press(|s: &mut UiState<A>| s.chatlist.filter.clear())
                    .child(sym("close", 14.0).color(tone(active_palette().text_muted))),
            )
    })
}

pub(crate) use crate::avatar::rgb as tone;

fn collapsed<A: Actions>(s: &UiState<A>, id: &str) -> bool {
    app(s).is_some_and(|app| app.collapsed.contains(id))
}

pub fn pane<A: Actions + 'static>(s: &UiState<A>, width: f32) -> El {
    let searching = s.global_search.results.is_some();
    let mut list = col()
        .key("chat-list")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if searching {
        list = list.child(crate::search::results_list(s));
    } else {
        if !current_filter(s).is_active() {
            list = list.child(quick_views(s));
        }
        let filters = current_filter(s).pills;
        if combined(s)
            && filters
                .iter()
                .all(|pill| matches!(pill, Pill::Unread | Pill::Channels))
        {
            list = list.child(crate::view_channels::teams(s));
        }
        if !filters.contains(&Pill::Channels) {
            list = list.child(chat_sections(s));
        }
    }
    col()
        .key("chats")
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(tone(active_palette().surface))
        .child(header::<A>(s))
        .child(status(s))
        .child(crate::search::search_box(s))
        .children(filter_field(s))
        .child(filter_chips(s))
        .child(list)
}

fn header<A: Actions + 'static>(s: &UiState<A>) -> El {
    let p = active_palette();
    let filtering = s.chatlist.filter_open
        || !s.chatlist.filters.is_empty()
        || !s.chatlist.filter.text.trim().is_empty();
    let filter_label = if s.chatlist.filter_open {
        chat_filter::filter_close_box()
    } else {
        chat_filter::filter_show_box()
    };
    let mut bar = row()
        .key("chat-header")
        .w_full()
        .h(HEADER_H)
        .pl(16.0)
        .pr(12.0)
        .gap(6.0)
        .center_y()
        .child(
            text(tr("common.chat"))
                .font(ts(16.0, 700.0))
                .color(tone(p.foreground))
                .grow(1.0)
                .min_w(0.0),
        );
    for (key, glyph) in [
        ("chat-more", "more_horiz"),
        ("chat-filter", "filter_alt"),
        ("chat-new", "edit"),
    ] {
        // New chat sits on a permanent raised fill; the filter button only lights up while in use.
        let active = match key {
            "chat-new" => s.chatlist.manage.new_chat_open,
            "chat-filter" => filtering,
            _ => false,
        };
        let rest = if key == "chat-new" {
            tone(p.surface_raised)
        } else {
            Color::TRANSPARENT
        };
        let icon_color = if key == "chat-filter" && active {
            p.accent_text
        } else {
            p.text_soft
        };
        let mut button = row()
            .key(key)
            .size(ICON_BUTTON, ICON_BUTTON)
            .center()
            .radius(8.0)
            .fill(if active { tone(p.popup_hover) } else { rest })
            .hover(tone(p.popup_hover))
            .child(sym(glyph, 16.0).color(tone(icon_color)));
        button = match key {
            "chat-new" => button
                .label(tr("sidebar.new_chat"))
                .help(tr("sidebar.new_chat_shortcut"))
                .on_press(|s: &mut UiState<A>| crate::new_chat::open(s)),
            "chat-more" => button
                .label(tr("sidebar.more_options"))
                .help(tr("sidebar.more_options"))
                .on_press(|s: &mut UiState<A>| s.chatlist.more = !s.chatlist.more),
            _ => button
                .label(filter_label.clone())
                .help(tr_with(
                    "sidebar.filter.show_shortcut",
                    &[("label", &filter_label)],
                ))
                .on_press_tx(|s: &mut UiState<A>, tx| {
                    if s.chatlist.filter_open {
                        s.chatlist.filter_open = false;
                        s.chatlist.filter.clear();
                    } else {
                        open_filter(s, tx);
                    }
                }),
        };
        bar = bar.child(button);
    }
    bar
}

fn status<A: Actions>(s: &UiState<A>) -> El {
    if s.status.is_empty() {
        return el();
    }
    row().w_full().px(16.0).pb(4.0).child(
        text(s.status.clone())
            .font(ts(12.0, 400.0))
            .color(tone(active_palette().text_muted))
            .truncate()
            .grow(1.0)
            .min_w(0.0),
    )
}

/// The overflow pills (Mentions, Muted) show only while active, as in GPUI; the shortcut can turn them on.
fn filter_chips<A: Actions + 'static>(s: &UiState<A>) -> El {
    let overflow: Vec<Pill> = Pill::OVERFLOW
        .into_iter()
        .filter(|pill| s.chatlist.filters.contains(pill))
        .collect();
    let primary: Vec<Pill> = Pill::PRIMARY
        .into_iter()
        .chain(combined(s).then_some(Pill::Channels))
        .collect();
    col()
        .w_full()
        .child(chips(s, &primary))
        .children((!overflow.is_empty()).then(|| chips(s, &overflow)))
}

fn chips<A: Actions + 'static>(s: &UiState<A>, pills: &[Pill]) -> El {
    let mut bar = row().w_full().flex_wrap().px(16.0).pb(8.0).gap(6.0);
    let filter = current_filter(s);
    for &pill in pills {
        let on = s.chatlist.filters.contains(&pill);
        bar = bar.child(
            chip(&format!("filter-{}", pill_key(pill)), &pill.label(), on)
                .disabled(filter.is_disabled(pill))
                .on_press(move |s: &mut UiState<A>| toggle_filter(s, pill)),
        );
    }
    bar
}

/// A filter pill; the Teams list's Unread pill looks the same.
pub(crate) fn chip(key: &str, label: &str, on: bool) -> El {
    let p = active_palette();
    row()
        .key(key.to_owned())
        .h(CHIP_H)
        .px(12.0)
        .center_y()
        .radius(999.0)
        .fill(if on {
            tone(p.accent)
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, tone(if on { p.accent } else { p.border_strong }))
        .hover(tone(if on { p.accent } else { p.row_hover }))
        .label(label.to_owned())
        .child(
            text(label.to_owned())
                .font(ts(12.0, 400.0))
                .color(tone(if on { p.on_accent } else { p.text_soft })),
        )
}

/// A collapsible header with a chevron. Shows the unread count as a pill while folded.
pub(crate) fn section_header<A: Actions + 'static>(
    s: &UiState<A>,
    id: &str,
    label: &str,
    unread: u32,
) -> El {
    let p = active_palette();
    let open = !collapsed(s, id);
    let key = id.to_owned();
    let mut header = row()
        .key(format!("section-{id}"))
        .w_full()
        .h(SECTION_H)
        .mt(4.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .hover(tone(p.row_hover))
        .on_press(move |s: &mut UiState<A>| update(s, |state, cx| state.toggle_collapsed(&key, cx)))
        .child(
            sym(
                if open {
                    "keyboard_arrow_down"
                } else {
                    "keyboard_arrow_right"
                },
                12.0,
            )
            .color(tone(p.text_muted)),
        )
        .child(
            text(label.to_owned())
                .font(ts(12.0, 600.0))
                .color(tone(p.text_soft))
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    if !open && unread > 0 {
        header = header.child(count_pill(unread, false));
    }
    header
}

/// The unread count; grey for a muted chat, as GPUI's `count_badge`.
pub(crate) fn count_pill(count: u32, muted: bool) -> El {
    let p = active_palette();
    row()
        .h(18.0)
        .min_w(18.0)
        .px(5.0)
        .center()
        .radius(9.0)
        .fill(tone(if muted { p.badge_muted } else { p.accent }))
        .child(
            text(count.to_string())
                .font(ts(11.0, 600.0))
                .color(tone(p.on_accent)),
        )
}

fn quick_views<A: Actions + 'static>(s: &UiState<A>) -> El {
    let p = active_palette();
    let mut list = col()
        .key("quick-views")
        .w_full()
        .px(6.0)
        .child(section_header(
            s,
            QUICK_VIEWS,
            &tr("sidebar.quick_views"),
            0,
        ));
    if collapsed(s, QUICK_VIEWS) {
        return list;
    }
    for (view, label, glyph) in QUICK {
        list = list.child(
            row()
                .key(format!("quick-{label}"))
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .hover(tone(p.row_hover))
                .on_press(move |s: &mut UiState<A>| {
                    let view = match view {
                        state::app_state::QuickView::Mentions => {
                            crate::quick_views::QuickView::Mentions
                        }
                        state::app_state::QuickView::Drafts => {
                            crate::quick_views::QuickView::Drafts
                        }
                        state::app_state::QuickView::Saved => crate::quick_views::QuickView::Saved,
                    };
                    crate::screens::navigate(s, crate::screens::Screen::Chat);
                    s.chatlist.quick_view = Some(view);
                    if view == crate::quick_views::QuickView::Saved {
                        s.chatlist.saved = None;
                        s.actions.load_saved();
                    }
                })
                .child(sym(glyph, 18.0).color(tone(p.text_soft)))
                .child(
                    text(view.title())
                        .font(ts(13.0, 400.0))
                        .color(tone(p.foreground))
                        .truncate(),
                ),
        );
    }
    list
}

fn section_ids<A: Actions>(s: &UiState<A>) -> Vec<String> {
    sections(s).into_iter().map(|section| section.id).collect()
}

pub fn more_menu<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    if let Some(layer) = section_layer(s) {
        return Some(layer);
    }
    if !s.chatlist.more {
        return None;
    }
    let p = active_palette();
    let mut menu = col()
        .key("chat-more-menu")
        .w(220.0)
        .padding(6.0)
        .gap(4.0)
        .radius(8.0)
        .fill(tone(p.popup))
        .border(1.0, tone(p.border))
        .anchored("chat-more", Side::Bottom, Align::End, 4.0)
        .modal(true, |s: &mut UiState<A>| {
            s.chatlist.more = false;
            s.chatlist.customize = false;
        });
    if s.chatlist.customize {
        let current = combined(s);
        for (key, combined) in [
            ("settings.chats.combined", true),
            ("settings.chats.separate", false),
        ] {
            menu = menu.child(crate::controls::menu_item::<A>(
                key,
                &tr(key),
                None,
                current == combined,
                move |s| {
                    update(s, |state, cx| {
                        state.set_chat_section(ChatSection::CombinedView, combined, cx)
                    });
                    s.chatlist.more = false;
                    s.chatlist.customize = false;
                    if !combined {
                        s.screens.screen = if s
                            .selected
                            .as_deref()
                            .is_some_and(|id| s.channel(id).is_some())
                        {
                            crate::screens::Screen::Teams
                        } else {
                            crate::screens::Screen::Chat
                        };
                    }
                },
            ));
        }
        return Some(menu);
    }
    menu = menu.child(crate::controls::menu_item::<A>(
        "chats-customize",
        &tr("rune.customize_view"),
        None,
        false,
        |s| s.chatlist.customize = true,
    ));
    if !s.read_only {
        menu = menu.child(crate::controls::menu_item::<A>(
            "chats-read-all",
            &tr("sidebar.mark_all_read"),
            None,
            false,
            |s: &mut UiState<A>| {
                s.chatlist.more = false;
                update(s, |state, cx| state.mark_all_chats_read(cx));
            },
        ));
    }
    menu = menu.child(crate::controls::menu_item::<A>(
        "chats-collapse-all",
        &tr("sidebar.collapse_all"),
        None,
        false,
        |s: &mut UiState<A>| {
            s.chatlist.more = false;
            let ids = section_ids(s);
            update(s, |state, cx| state.collapse_sections(&ids, cx));
        },
    ));
    if !s.read_only {
        let previews = app(s).is_some_and(previews_on);
        menu = menu.child(crate::controls::menu_item::<A>(
            "chats-previews",
            &tr("sidebar.show_message_previews"),
            previews.then_some("check"),
            previews,
            move |s: &mut UiState<A>| {
                s.chatlist.more = false;
                update(s, |state, cx| {
                    state.set_chat_section(ChatSection::MessagePreviews, !previews, cx)
                });
            },
        ));
        // GPUI: a rule separates the bulk actions from New section.
        menu = menu.child(
            el().key("chats-more-rule")
                .w_full()
                .h(1.0)
                .fill(tone(p.border)),
        );
        menu = menu.child(crate::controls::menu_item::<A>(
            "chats-new-section",
            &tr("sidebar.new_section"),
            None,
            false,
            |s: &mut UiState<A>| {
                s.chatlist.more = false;
                open_section_dialog(s, SectionDialog::New, "");
            },
        ));
    }
    Some(menu)
}

fn open_section_dialog<A: Actions>(s: &mut UiState<A>, dialog: SectionDialog, name: &str) {
    s.chatlist.section_menu = None;
    s.chatlist.section_name = TextEdit::new(name);
    s.chatlist.section_dialog = Some(dialog);
}

/// The section header menu, or the name or delete dialog it opened.
fn section_layer<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    if let Some(dialog) = &s.chatlist.section_dialog {
        return Some(section_dialog(s, dialog));
    }
    let (target, x, y) = s.chatlist.section_menu.as_ref()?;
    let p = active_palette();
    let close = |s: &mut UiState<A>| s.chatlist.section_menu = None;
    let read_only = target.read_only;
    let mut menu = col()
        .key("section-menu")
        .w(220.0)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(tone(p.popup))
        .border(1.0, tone(p.border_strong));
    let rule = |key: &str| {
        el().key(key.to_owned())
            .w_full()
            .h(1.0)
            .fill(tone(p.border))
    };
    if target.user_created {
        let (id, name) = (target.id.clone(), target.name.clone());
        menu = menu.child(
            crate::controls::menu_item::<A>(
                "section-rename",
                &tr("sidebar.rename_section"),
                Some("edit"),
                false,
                move |s| {
                    open_section_dialog(
                        s,
                        SectionDialog::Rename {
                            folder_id: id.clone(),
                        },
                        &name,
                    )
                },
            )
            .disabled(read_only),
        );
    }
    if target.movable {
        for (key, label, neighbour) in [
            ("section-move-up", "sidebar.move_up", &target.previous_id),
            ("section-move-down", "sidebar.move_down", &target.next_id),
        ] {
            let (id, neighbour) = (target.id.clone(), neighbour.clone());
            let disabled = read_only || neighbour.is_none();
            menu = menu.child(
                crate::controls::menu_item::<A>(key, &tr(label), None, false, move |s| {
                    s.chatlist.section_menu = None;
                    if let Some(neighbour) = &neighbour {
                        update(s, |state, cx| state.move_section(&id, neighbour, cx));
                    }
                })
                .disabled(disabled),
            );
        }
        menu = menu.child(rule("section-menu-rule"));
    }
    menu = menu.child(
        crate::controls::menu_item::<A>(
            "section-new",
            &tr("sidebar.new_section"),
            Some("add"),
            false,
            |s| open_section_dialog(s, SectionDialog::New, ""),
        )
        .disabled(read_only),
    );
    if target.user_created {
        let (id, name) = (target.id.clone(), target.name.clone());
        menu = menu.child(rule("section-delete-rule")).child(
            crate::controls::menu_item::<A>(
                "section-delete",
                &tr("sidebar.delete_section"),
                None,
                false,
                move |s| {
                    open_section_dialog(
                        s,
                        SectionDialog::Delete {
                            folder_id: id.clone(),
                            name: name.clone(),
                        },
                        "",
                    )
                },
            )
            .disabled(read_only),
        );
    }
    Some(
        el().key("section-menu-layer")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(
                el().key("section-menu-backdrop")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .on_press(close),
            )
            .child(menu.pin(Some(*x), Some(*y), None, None)),
    )
}

fn section_dialog<A: Actions + 'static>(s: &UiState<A>, dialog: &SectionDialog) -> El {
    let close = |s: &mut UiState<A>| s.chatlist.section_dialog = None;
    let mut body = col().w_full().gap(12.0).padding(16.0);
    let buttons = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(crate::screens::button(
            &tr("common.cancel"),
            "section-dialog-cancel",
            move |s: &mut UiState<A>, _| close(s),
        ));
    let buttons = match dialog {
        SectionDialog::Delete { folder_id, name } => {
            let heading = tr_with(
                "sidebar.delete_section_title",
                &[(
                    "name",
                    &state::notice::truncated(name, state::chat_actions::TITLE_LIMIT),
                )],
            );
            body = body
                .child(text(heading).font(ts(16.0, 600.0)).wrap())
                .child(
                    text(tr("sidebar.delete_section_detail"))
                        .font(ts(13.0, 400.0))
                        .wrap(),
                );
            let folder_id = folder_id.clone();
            buttons.child(crate::screens::button(
                &tr("common.delete"),
                "section-dialog-confirm",
                move |s: &mut UiState<A>, _| {
                    s.chatlist.section_dialog = None;
                    update(s, |state, cx| state.delete_section(&folder_id, cx));
                },
            ))
        }
        SectionDialog::New | SectionDialog::Rename { .. } => {
            let (title, confirm) = if *dialog == SectionDialog::New {
                (tr("sidebar.new_section"), tr("common.create"))
            } else {
                (tr("sidebar.rename_section"), tr("section_dialog.rename"))
            };
            body = body.child(text(title).font(ts(16.0, 600.0))).child(
                text_input(&s.chatlist.section_name, ts(14.0, 400.0))
                    .key("section-name")
                    .label(tr("section_dialog.name_placeholder"))
                    .placeholder(
                        tr("section_dialog.name_placeholder"),
                        tone(active_palette().text_muted),
                    )
                    .w_full()
                    .on_edit(|s: &mut UiState<A>| &mut s.chatlist.section_name),
            );
            let dialog = dialog.clone();
            buttons.child(crate::screens::button(
                &confirm,
                "section-dialog-confirm",
                move |s: &mut UiState<A>, _| {
                    let Some(name) =
                        state::section_actions::clean_section_name(&s.chatlist.section_name.text)
                    else {
                        return;
                    };
                    s.chatlist.section_dialog = None;
                    match &dialog {
                        SectionDialog::Rename { folder_id } => {
                            update(s, |state, cx| state.rename_section(folder_id, &name, cx))
                        }
                        _ => update(s, |state, cx| state.create_section(&name, cx)),
                    }
                },
            ))
        }
    };
    crate::shortcuts::card("section-dialog", 380.0, body.child(buttons), close)
}

/// One virtual row of the chat sections.
#[derive(Debug)]
enum SidebarRow {
    NoMatches,
    Header {
        section: Section,
        menu: SectionMenuTarget,
    },
    Chat(ChatItem),
    Channel(String),
    More(String, usize),
    Hint(String),
    /// Past the other chats: painting it asks for older chats, as GPUI does on scroll.
    Older,
}

fn chat_sections<A: Actions + 'static>(s: &UiState<A>) -> El {
    use SidebarRow::*;
    let Some(app) = app(s) else {
        return el();
    };
    let sections = sections(s);
    let filter = current_filter(s);
    let menus = section_menu_targets(&sections, &app.directory, s.read_only);
    let mut rows = Vec::new();
    if filter.is_active() && chat_filter::has_no_matches(&sections, s.selected.as_deref()) {
        rows.push(NoMatches);
    }
    let (has_older, loading_older) = app.older_chats();
    for (section, menu) in sections.into_iter().zip(menus) {
        let (id, collapsed, kind) = (section.id.clone(), section.collapsed, section.kind);
        let (hidden, expanded, hint) = (
            section.hidden_count,
            section.list_expanded,
            section.show_empty_hint,
        );
        let items = section.items.clone();
        rows.push(Header { section, menu });
        if collapsed {
            continue;
        }
        for item in items {
            if item.team_id.is_some() {
                rows.push(Channel(item.id));
            } else {
                rows.push(Chat(item));
            }
        }
        if kind == SectionKind::Others && (has_older || loading_older) {
            rows.push(Older);
        }
        if hidden > 0 || expanded {
            rows.push(More(id.clone(), hidden));
        }
        if hint {
            rows.push(Hint(id));
        }
    }
    let compact = !previews_on(app);
    let version = format!(
        "{rows:?}|{:?}|{compact}|{loading_older}|{:?}|{}",
        s.selected,
        s.chatlist.dragging,
        rows.iter()
            .filter_map(|row| match row {
                Chat(item) => Some(
                    local_preview(s, &item.id).unwrap_or_default()
                        + &format!("{:?}", s.details.get(&item.id))
                ),
                _ => None,
            })
            .collect::<String>()
    );
    let rows = Rc::new(rows);
    let (keys, paint) = (rows.clone(), rows.clone());
    col()
        .key("chat-rows")
        .w_full()
        .px(6.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            rows.len(),
            if compact { COMPACT_ROW_H } else { CHAT_ROW_H },
            move |_: &UiState<A>, i| {
                Cow::Owned(match &keys[i] {
                    NoMatches => "filter-no-matches".to_owned(),
                    Header { section, .. } => format!("heading-{}", section.id),
                    Chat(item) => format!("chat-{}", item.id),
                    Channel(id) => format!("folder-channel-{id}"),
                    Hint(id) => format!("empty-{id}"),
                    More(id, _) => format!("more-{id}"),
                    Older => "chats-older".to_owned(),
                })
            },
            move |s: &UiState<A>, i| match &paint[i] {
                NoMatches => text(chat_filter::filter_no_matches()).px(12.0),
                Header { section, menu } => sections_header(s, section, menu),
                Chat(item) => render_chat(s, item, compact),
                Channel(id) => crate::view_channels::folder_channel(s, id, compact),
                Hint(_) => text(empty_folder_hint())
                    .font(ts(12.0, 400.0))
                    .color(tone(active_palette().text_faint))
                    .px(16.0),
                More(id, count) => see_more::<A>(id, *count),
                Older => {
                    // ponytail: painting the row is the scroll trigger; the engine ignores
                    // repeats while it loads, as GPUI's `wants_older_chats` does.
                    if let Some(app) = self::app(s) {
                        app.request_older_chats();
                    }
                    let loading = self::app(s).is_some_and(|app| app.older_chats().1);
                    row()
                        .w_full()
                        .h(SECTION_H)
                        .pl(16.0 + AVATAR + 12.0)
                        .center_y()
                        .children(loading.then(|| {
                            text(tr("sidebar.loading_older"))
                                .font(ts(12.5, 400.0))
                                .color(tone(active_palette().text_faint))
                        }))
                }
            },
        )
        .virtual_rows_version((version, crate::theme::version()))
}

fn see_more<A: Actions + 'static>(id: &str, count: usize) -> El {
    let id = id.to_owned();
    let label = if count == 0 {
        tr("sidebar.see_less")
    } else {
        tr_with("sidebar.see_more", &[("count", &count.to_string())])
    };
    row()
        .w_full()
        .h(SECTION_H)
        .center_y()
        .pl(10.0 + AVATAR + 12.0)
        .radius(6.0)
        .hover(tone(active_palette().row_hover))
        .child(
            text(label)
                .font(ts(12.5, 400.0))
                .color(tone(active_palette().accent_text)),
        )
        .on_press(move |s: &mut UiState<A>| {
            update(s, |state, cx| state.toggle_list_expanded(&id, cx))
        })
}

/// A chat section header: folds on click, opens the section menu on right-click or from "...",
/// and takes chats dropped on it.
fn sections_header<A: Actions + 'static>(
    s: &UiState<A>,
    section: &Section,
    menu: &SectionMenuTarget,
) -> El {
    let p = active_palette();
    let live = section.collapsed
        && section.items.iter().any(|item| {
            item.team_id.is_some()
                && app(s).is_some_and(|app| app.running_meeting(&item.id).is_some())
        });
    let toggle = section.id.clone();
    let (right_click, more) = (menu.clone(), menu.clone());
    let mut header = row()
        .key(format!("section-{}", section.id))
        .w_full()
        .h(SECTION_H)
        .mt(4.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .hover(tone(p.row_hover))
        .hover_group()
        .label(section.name.clone())
        .on_press(move |s: &mut UiState<A>| {
            update(s, |state, cx| state.toggle_collapsed(&toggle, cx))
        })
        .on_secondary_press(move |s: &mut UiState<A>, at, _| {
            s.chatlist.section_menu = Some((right_click.clone(), at.x, at.y));
        })
        .child(
            sym(
                if section.collapsed {
                    "keyboard_arrow_right"
                } else {
                    "keyboard_arrow_down"
                },
                12.0,
            )
            .color(tone(p.text_muted)),
        )
        .child(
            text(section.name.clone())
                .font(ts(12.0, 600.0))
                .color(tone(p.text_soft))
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    if s.chatlist.dragging.is_some() && drop_target(section).is_some() {
        header = header.border(1.0, tone(p.accent));
    }
    if section.collapsed && section.unread_chats > 0 {
        header = header.child(count_pill(section.unread_chats, false));
    }
    if live {
        header = header.child(sym("meeting_live", 15.0).color(tone(p.accent_text)));
    }
    header.child(
        row()
            .key(format!("section-more-{}", section.id))
            .size(24.0, 24.0)
            .center()
            .radius(6.0)
            .hover(tone(p.popup_hover))
            .group_opacity(0.0, 1.0)
            .label(tr("sidebar.more_options"))
            .on_pointer_move(|s: &mut UiState<A>, at| s.chatlist.manage.anchor = (at.x, at.y))
            .on_press(move |s: &mut UiState<A>| {
                let (x, y) = s.chatlist.manage.anchor;
                s.chatlist.section_menu = Some((more.clone(), x, y));
            })
            .child(sym("more_horiz", 14.0).color(tone(p.text_soft))),
    )
}

/// Rune's own unsent text for a chat: the draft, or that a send failed.
fn local_preview<A: Actions>(s: &UiState<A>, id: &str) -> Option<String> {
    if s.chat_send_failed(id) {
        return Some(tr("sidebar.not_sent"));
    }
    s.chat_draft(id)
        .map(|draft| format!("{} {draft}", tr("sidebar.draft_prefix")))
}

/// One chat from the chat list search: the shared row when the state knows it.
pub(crate) fn chat_row<A: Actions + 'static>(s: &UiState<A>, i: usize) -> El {
    let chat = &s.chats[i];
    let item = sections(s)
        .into_iter()
        .flat_map(|section| section.items)
        .find(|item| item.id == chat.id)
        .unwrap_or_else(|| ChatItem {
            id: chat.id.clone(),
            title: chat.title.clone(),
            time_label: chat.when.clone(),
            preview: Preview::Text {
                prefix: None,
                text: chat.preview.clone(),
            },
            unread: if chat.unread {
                Unread::Dot
            } else {
                Unread::None
            },
            importance: MessageImportance::Normal,
            muted: false,
            is_group: false,
            member_count: 0,
            avatar: state::sidebar_model::AvatarSpec::Meeting,
            presence_user: None,
            folder_id: None,
            team_id: None,
        });
    let compact = app(s).is_some_and(|app| !previews_on(app));
    render_chat(s, &item, compact)
}

/// Teams chat list: the red Important or Urgent glyph while the last unread message is marked.
fn importance_glyph(importance: MessageImportance) -> Option<&'static str> {
    match importance {
        MessageImportance::Normal => None,
        MessageImportance::High => Some("priority_high"),
        MessageImportance::Urgent => Some("notification_important_fill"),
    }
}

fn importance_marker(importance: MessageImportance) -> Option<El> {
    let glyph = importance_glyph(importance)?;
    Some(
        sym(glyph, 16.0)
            .color(tone(active_palette().red))
            .label(format!("{importance:?}")),
    )
}

/// The unread marker, as GPUI's `unread_marker`: a count or a dot, grey when muted, none when
/// the chat only counts silently.
fn unread_marker(unread: Unread, muted: bool) -> Option<El> {
    let p = active_palette();
    match unread {
        Unread::None | Unread::Silent => None,
        Unread::Dot => Some(
            el().key("unread-dot")
                .size(8.0, 8.0)
                .radius(4.0)
                .fill(tone(if muted { p.badge_muted } else { p.accent })),
        ),
        Unread::Count(count) => Some(count_pill(count, muted).key("unread-count")),
    }
}

/// The name weight and colour of `chat_name_style`.
pub(crate) fn name_font(style: state::sidebar_model::NameStyle, size: f32) -> (TextStyle, Color) {
    let p = active_palette();
    let weight = match style.weight {
        NameWeight::Regular => 400.0,
        NameWeight::Semibold => 600.0,
        NameWeight::Bold => 700.0,
    };
    let color = if style.highlighted {
        p.foreground
    } else {
        p.text_muted
    };
    (ts(size, weight), tone(color))
}

fn render_chat<A: Actions + 'static>(s: &UiState<A>, item: &ChatItem, compact: bool) -> El {
    let p = active_palette();
    let selected = s.selected.as_deref() == Some(item.id.as_str());
    let unread = item.unread.is_unread();
    let (font, color) = name_font(chat_name_style(unread, selected), 14.0);
    let title = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .child(
            text(item.title.clone())
                .font(font)
                .color(color)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(item.time_label.clone())
                .font(ts(11.0, 400.0))
                .color(tone(if unread { p.accent_text } else { p.text_muted })),
        );
    let markers = row()
        .gap(4.0)
        .center_y()
        .children(importance_marker(item.importance))
        .children(unread_marker(item.unread, item.muted));
    let lines = if compact {
        row()
            .grow(1.0)
            .min_w(0.0)
            .gap(8.0)
            .center_y()
            .child(title)
            .child(markers)
    } else {
        let preview_color = if matches!(item.preview, Preview::Typing(_)) {
            p.accent_text
        } else if unread {
            p.text_strong
        } else {
            p.text_muted
        };
        let preview = local_preview(s, &item.id)
            .filter(|_| !selected)
            .or_else(|| preview_text(&item.preview).map(|(text, _)| text))
            .unwrap_or_default();
        col().grow(1.0).min_w(0.0).gap(2.0).child(title).child(
            row()
                .w_full()
                .h(18.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(preview)
                        .font(ts(12.0, 400.0))
                        .color(tone(preview_color))
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(markers),
        )
    };
    let (open, menu, warm, drag) = (
        item.id.clone(),
        item.id.clone(),
        item.id.clone(),
        item.id.clone(),
    );
    let mut card = row()
        .w_full()
        .h(if compact { COMPACT_ROW_H } else { CHAT_ROW_H })
        .px(10.0)
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .hover(tone(p.row_hover))
        .hover_group()
        .on_press_tx(move |s: &mut UiState<A>, tx: &mut Tx| open_chat(s, &open, tx))
        .on_secondary_press(move |s: &mut UiState<A>, at, _| {
            crate::chat_menu::open_menu(s, &menu, at.x, at.y)
        })
        .on_hover(move |s: &mut UiState<A>| {
            if let Some(app) = s.app.as_mut() {
                app.state.warm_chat(&warm);
            }
        })
        .on_drag(move |s: &mut UiState<A>, drag_event, tx| on_drag(s, &drag, drag_event, tx))
        .child(crate::avatar::chat(
            s,
            &item.title,
            &item.id,
            if compact { COMPACT_AVATAR } else { AVATAR },
        ))
        .children(
            item.muted
                .then(|| sym("notifications_off", 14.0).color(tone(p.text_muted))),
        )
        .child(lines)
        .child(more_button::<A>(&item.id));
    if selected {
        card = card.fill(tone(p.surface_raised));
    }
    if s.chatlist.dragging.as_deref() == Some(item.id.as_str()) {
        card = card.opacity(0.5);
    }
    card
}

/// Drags a chat onto a section header (into or out of that folder) or onto a chat of a folder
/// (to that place in it), as GPUI's `drag_over` and `on_drop`.
fn on_drag<A: Actions + 'static>(s: &mut UiState<A>, id: &str, drag: &mut Drag, tx: &mut Tx) {
    match drag.phase {
        Phase::Down => {}
        Phase::Move => {
            if s.chatlist.dragging.is_none() && drag.dx.hypot(drag.dy) > DRAG_SLOP {
                s.chatlist.dragging = Some(id.to_owned());
            }
        }
        Phase::Up => {
            let dragged = s.chatlist.dragging.take();
            if drag.cancelled() || dragged.is_none() {
                return;
            }
            let [x, y] = drag.window_point();
            let id = id.to_owned();
            tx.element_at_in("chat-rows", x, y, move |s: &mut UiState<A>, picked, _| {
                if let Some(picked) = picked {
                    drop_chat(s, &id, picked.path());
                }
            });
        }
    }
}

fn drop_chat<A: Actions>(s: &mut UiState<A>, id: &str, path: &str) {
    let Some(row) = path
        .split('/')
        .skip_while(|segment| *segment != "chat-rows")
        .nth(1)
    else {
        return;
    };
    let sections = sections(s);
    if let Some(section_id) = row.strip_prefix("heading-") {
        let Some(target) = sections
            .iter()
            .find(|section| section.id == section_id)
            .and_then(drop_target)
        else {
            return;
        };
        update(s, |state, cx| state.move_chat(id, target.as_deref(), cx));
    } else if let Some(target_id) = row.strip_prefix("chat-") {
        let Some(folder_id) = sections
            .iter()
            .flat_map(|section| &section.items)
            .find(|item| item.id == target_id)
            .and_then(|item| item.folder_id.clone())
            .filter(|folder_id| !state::data::is_pending_folder(folder_id))
        else {
            return;
        };
        let target_id = target_id.to_owned();
        update(s, |state, cx| {
            // ponytail: Rune draws no drop line, so the drag direction picks the side.
            let edge = state
                .directory
                .edge_from_drag_direction(&folder_id, id, &target_id);
            state.drop_chat_on(id, &target_id, edge, &folder_id, cx)
        });
    }
}

/// The "..." that shows while the row is hovered and opens its context menu. The pointer point
/// is tracked over the button because a press carries none.
fn more_button<A: Actions + 'static>(id: &str) -> El {
    let p = active_palette();
    let id = id.to_owned();
    row()
        .key(format!("chat-more-{id}"))
        .pin(None, Some(24.0), Some(6.0), None)
        .size(24.0, 24.0)
        .center()
        .radius(6.0)
        .fill(tone(p.surface_raised))
        .hover(tone(p.popup_hover))
        .group_opacity(0.0, 1.0)
        .on_pointer_move(|s: &mut UiState<A>, at| s.chatlist.manage.anchor = (at.x, at.y))
        .on_press(move |s: &mut UiState<A>| {
            let (x, y) = s.chatlist.manage.anchor;
            crate::chat_menu::open_menu(s, &id, x, y);
        })
        .child(sym("more_horiz", 14.0).color(tone(p.text_soft)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rune::{Env, Runtime};

    pub(crate) struct Quiet;

    impl Actions for Quiet {
        fn open(&self, _conversation_id: &str) {}
        fn send(
            &self,
            _target: crate::types::SendTarget,
            _text: String,
            _files: Vec<teams_core::FileReference>,
        ) {
        }
    }

    /// A window over the hosted demo `AppState`, with the demo's chats and teams, as `--demo`.
    pub(crate) fn hosted<A: Actions + 'static>(actions: A) -> Runtime<UiState<A>> {
        let store = std::sync::Arc::new(store::Store::open_in_memory().expect("demo store"));
        state::demo::seed(&store);
        let mut app = crate::app_host::Hosted::new(
            store,
            state::app_state::Mode {
                demo: true,
                ..Default::default()
            },
            std::sync::Arc::new(|| {}),
        );
        state::demo::seed_directory(&mut app.state);
        let mut s = UiState::new(actions);
        s.apply(crate::types::Update::Chats(crate::bridge::chat_rows(
            app.state.sidebar.chats.clone(),
            chrono::Local::now(),
        )));
        s.apply(crate::types::Update::Teams(crate::bridge::team_rows(
            app.state.sidebar.teams.clone(),
        )));
        s.app = Some(app);
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut rt = Runtime::new(s, crate::ui::view::<A>, (1000.0, 900.0), env);
        rt.frame(0.0);
        rt
    }

    pub(crate) fn demo() -> Runtime<UiState<Quiet>> {
        hosted(Quiet)
    }

    pub(crate) fn frame<A: Actions>(rt: &mut Runtime<UiState<A>>) {
        if let Some(app) = rt.state.app.as_mut() {
            app.pump();
        }
        rt.frame(1.0 / 60.0);
    }

    pub(crate) fn click<A: Actions>(rt: &mut Runtime<UiState<A>>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        frame(rt);
    }

    fn right_click(rt: &mut Runtime<UiState<Quiet>>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        frame(rt);
    }

    fn sections_of(rt: &Runtime<UiState<Quiet>>) -> Vec<Section> {
        sections(&rt.state)
    }

    fn first_chat(rt: &Runtime<UiState<Quiet>>, kind: SectionKind) -> ChatItem {
        sections_of(rt)
            .into_iter()
            .find(|section| section.kind == kind)
            .and_then(|section| {
                section
                    .items
                    .into_iter()
                    .find(|item| item.team_id.is_none())
            })
            .expect("a chat in the section")
    }

    fn menu_keys(rt: &Runtime<UiState<Quiet>>, prefix: &str) -> Vec<String> {
        rt.elements()
            .iter()
            .filter(|e| {
                e.role == "menuitem" && e.key.as_deref().is_some_and(|k| k.starts_with(prefix))
            })
            .filter_map(|e| e.key.clone())
            .collect()
    }

    #[test]
    fn chat_more_menu_follows_gpui_order_with_new_section_after_a_rule() {
        let mut rt = demo();
        click(&mut rt, "chat-more");
        assert_eq!(
            menu_keys(&rt, "chats-"),
            [
                "chats-customize",
                "chats-read-all",
                "chats-collapse-all",
                "chats-previews",
                "chats-new-section"
            ]
        );
        assert!(rt.find("chats-more-rule").is_some());
        for key in ["chats-read-all", "chats-collapse-all", "chats-new-section"] {
            let elements = rt.elements();
            let e = elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("no element {key}"));
            assert!(e.label.is_some() && e.focusable, "{key}");
            assert_eq!(e.fill.a, 0.0, "{key} is filled at rest");
        }
    }

    #[test]
    fn read_only_chat_more_menu_only_offers_view_actions() {
        let mut rt = demo();
        rt.update(|s, _| s.read_only = true);
        click(&mut rt, "chat-more");
        assert_eq!(
            menu_keys(&rt, "chats-"),
            ["chats-customize", "chats-collapse-all"]
        );
        assert!(rt.find("chats-more-rule").is_none());
    }

    #[test]
    fn mark_all_read_and_collapse_all_run_through_the_shared_state() {
        let mut rt = demo();
        assert!(
            rt.state
                .app
                .as_ref()
                .unwrap()
                .state
                .sidebar
                .chats
                .iter()
                .any(|c| c.unread)
        );
        click(&mut rt, "chat-more");
        click(&mut rt, "chats-read-all");
        let app = &rt.state.app.as_ref().unwrap().state;
        assert!(app.sidebar.chats.iter().all(|chat| !chat.unread));
        click(&mut rt, "chat-more");
        click(&mut rt, "chats-collapse-all");
        assert!(sections_of(&rt).iter().all(|section| section.collapsed));
        assert!(rt.find("chat-rows").is_some());
        let chat = rt.state.chats[0].id.clone();
        assert!(rt.find(&format!("chat-{chat}")).is_none());
    }

    #[test]
    fn previews_off_draws_one_line_rows() {
        let mut rt = demo();
        let chat = first_chat(&rt, SectionKind::Others);
        let height = |rt: &Runtime<UiState<Quiet>>| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(&format!("chat-{}", chat.id)))
                .map(|e| e.rect[3])
                .expect("chat row")
        };
        assert!((height(&rt) - CHAT_ROW_H).abs() < 1.0);
        click(&mut rt, "chat-more");
        click(&mut rt, "chats-previews");
        assert!(!previews_on(&rt.state.app.as_ref().unwrap().state));
        assert!((height(&rt) - COMPACT_ROW_H).abs() < 1.0);
    }

    #[test]
    fn unread_rows_show_a_count_or_a_dot_and_muted_chats_count_silently() {
        let rt = demo();
        for item in sections_of(&rt).iter().flat_map(|section| &section.items) {
            if item.muted {
                assert!(
                    !matches!(item.unread, Unread::Dot | Unread::Count(_))
                        || item.team_id.is_some(),
                    "{} rings while muted",
                    item.id
                );
            }
        }
        let marked: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| matches!(e.key.as_deref(), Some("unread-dot" | "unread-count")))
            .collect();
        assert!(!marked.is_empty(), "the demo has unread chats");
        assert_eq!(
            importance_glyph(MessageImportance::High),
            Some("priority_high")
        );
        assert_eq!(
            importance_glyph(MessageImportance::Urgent),
            Some("notification_important_fill")
        );
        assert_eq!(importance_glyph(MessageImportance::Normal), None);
    }

    #[test]
    fn section_menu_opens_on_right_click_and_creates_renames_and_deletes() {
        let mut rt = demo();
        let others = sections_of(&rt)
            .into_iter()
            .find(|section| section.kind == SectionKind::Others)
            .expect("other chats")
            .id;
        right_click(&mut rt, &format!("heading-{others}"));
        assert!(rt.find("section-new").is_some());
        assert!(rt.find("section-rename").is_none(), "Teams' own section");
        click(&mut rt, "section-new");
        rt.update(|s, _| s.chatlist.section_name = TextEdit::new("  Projects  "));
        frame(&mut rt);
        click(&mut rt, "section-dialog-confirm");
        let created = sections_of(&rt)
            .into_iter()
            .find(|section| section.name == "Projects")
            .expect("new section");
        right_click(&mut rt, &format!("heading-{}", created.id));
        click(&mut rt, "section-rename");
        rt.update(|s, _| s.chatlist.section_name = TextEdit::new("Archive"));
        frame(&mut rt);
        click(&mut rt, "section-dialog-confirm");
        assert!(
            sections_of(&rt)
                .iter()
                .any(|section| section.name == "Archive")
        );
        right_click(&mut rt, &format!("heading-{}", created.id));
        click(&mut rt, "section-delete");
        assert!(rt.find("section-dialog").is_some(), "delete asks first");
        click(&mut rt, "section-dialog-confirm");
        assert!(
            !sections_of(&rt)
                .iter()
                .any(|section| section.id == created.id)
        );
    }

    #[test]
    fn section_menu_moves_a_section_past_its_neighbour() {
        let mut rt = demo();
        let before: Vec<String> = sections_of(&rt).into_iter().map(|s| s.id).collect();
        let first = before[0].clone();
        right_click(&mut rt, &format!("heading-{first}"));
        click(&mut rt, "section-move-down");
        let after: Vec<String> = sections_of(&rt).into_iter().map(|s| s.id).collect();
        assert_eq!(after[1], first, "{before:?} -> {after:?}");
    }

    #[test]
    fn dragging_a_chat_onto_a_section_moves_it_there() {
        let mut rt = demo();
        let chat = first_chat(&rt, SectionKind::Others);
        let favorites = sections_of(&rt)
            .into_iter()
            .find(|section| section.kind == SectionKind::Favorites)
            .expect("favorites")
            .id;
        let (x, y) = rt.find(&format!("chat-{}", chat.id)).expect("chat row");
        let (tx, ty) = rt.find(&format!("heading-{favorites}")).expect("header");
        rt.pointer_down(x, y);
        rt.pointer_move(x, y + 10.0);
        rt.pointer_move(tx, ty);
        rt.pointer_up(tx, ty);
        frame(&mut rt);
        frame(&mut rt);
        let moved = sections_of(&rt)
            .into_iter()
            .find(|section| section.id == favorites)
            .expect("favorites");
        assert!(moved.items.iter().any(|item| item.id == chat.id));
        assert!(rt.state.chatlist.dragging.is_none());
        assert_ne!(rt.state.selected.as_deref(), Some(chat.id.as_str()));
    }

    #[test]
    fn clicking_a_shared_row_opens_that_chat() {
        let mut rt = demo();
        let chat = first_chat(&rt, SectionKind::Others);
        click(&mut rt, &format!("chat-{}", chat.id));
        assert_eq!(rt.state.selected.as_deref(), Some(chat.id.as_str()));
    }

    #[test]
    fn folding_a_section_persists_in_the_shared_state() {
        let mut rt = demo();
        let chat = first_chat(&rt, SectionKind::Others);
        let others = sections_of(&rt)
            .into_iter()
            .find(|section| section.kind == SectionKind::Others)
            .unwrap()
            .id;
        click(&mut rt, &format!("heading-{others}"));
        assert!(rt.find(&format!("chat-{}", chat.id)).is_none());
        assert!(
            rt.state
                .app
                .as_ref()
                .unwrap()
                .state
                .collapsed
                .contains(&others)
        );
        click(&mut rt, &format!("heading-{others}"));
        assert!(rt.find(&format!("chat-{}", chat.id)).is_some());
    }

    #[test]
    fn clicking_a_chip_narrows_the_shared_rows() {
        let mut rt = demo();
        click(&mut rt, "filter-unread");
        for section in sections_of(&rt) {
            assert!(section.items.iter().all(|item| item.unread.is_unread()
                || Some(item.id.as_str()) == rt.state.selected.as_deref()));
        }
    }

    #[test]
    fn the_channels_chip_filters_only_in_the_combined_view() {
        let mut rt = demo();
        rt.update(|s, _| s.chatlist.filters.push(Pill::Channels));
        for combined in [true, false] {
            rt.update(|s, _| {
                update(s, |state, cx| {
                    state.set_chat_section(ChatSection::CombinedView, combined, cx)
                })
            });
            frame(&mut rt);
            assert_eq!(rt.find("filter-channels").is_some(), combined);
            let pills = current_filter(&rt.state).pills;
            assert_eq!(pills.contains(&Pill::Channels), combined);
        }
    }

    #[test]
    fn overflow_pills_show_only_while_active() {
        let mut rt = demo();
        assert!(rt.find("filter-mentions").is_none());
        rt.update(|s, _| s.chatlist.filters.push(Pill::Mentions));
        frame(&mut rt);
        assert!(rt.find("filter-mentions").is_some());
        assert!(rt.find("filter-muted").is_none());
    }

    #[test]
    fn french_switcher_keeps_the_chat_group_and_result_keys() {
        let _guard = app_backend::ui_locale::locale_test_lock();
        app_backend::ui_locale::apply_locale("fr");
        let mut rt = demo();
        rt.update(|s, tx| crate::switcher::open(s, tx));
        frame(&mut rt);
        assert!(rt.elements().iter().any(|e| {
            e.key.as_deref() == Some("switcher-group-Chats")
                && e.text.as_deref() == Some("Conversations")
        }));
        app_backend::ui_locale::apply_locale("en");
    }
}

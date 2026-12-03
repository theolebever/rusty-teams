//! Property tests (ephyra): whatever a user types, the HTML we send keeps it as text.

use ephyra::gens;
use ephyra::prelude::*;
use teams_core::{Span, escape_html, html_to_spans, markdown_to_html};

/// Text dense in the characters markdown and HTML give a meaning to.
fn markupish() -> impl Gen<Value = String> {
    let chars = "<>&\"'*_`[]()-
 abceiprstx/:."
        .chars()
        .collect();
    gens::string_len(gens::pick_from(chars), 0..=40)
}

#[ephyra::test(gen = markupish())]
fn escaped_text_has_no_markup_characters(text: String) -> bool {
    !escape_html(&text).contains(['<', '>', '"', '\''])
}

#[ephyra::test(gen = markupish())]
fn escaped_text_parses_back_as_plain_text(text: String) -> bool {
    html_to_spans(&escape_html(&text))
        .iter()
        .all(|span| matches!(span, Span::Text(_) | Span::LineBreak))
}

#[ephyra::test(gen = markupish())]
fn a_message_never_carries_raw_script_or_unknown_tags(text: String) -> bool {
    let html = markdown_to_html(&text).to_lowercase();
    !html.contains("<script") && !html.contains("<at>")
}

//! Escaping-safe HTML builders for extension authors.
//!
//! [`Html`] is escaped by construction: [`Html::text`] runs every interpolated
//! value through Askama's own HTML escaper (the one the panel's templates use),
//! and [`Html::raw`] is the only, explicitly documented door for trusted
//! markup. No helper here returns a bare `String` of HTML.

use std::fmt;

/// A fragment of HTML, escaped by construction.
///
/// Build text with [`Html::text`], which escapes, and opt into trusted markup
/// with [`Html::raw`]. Pass the value to
/// [`ViewContext::page_html`](crate::ext::ViewContext::page_html) to render it
/// inside the admin shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Html(String);

impl Html {
    /// Escapes `value` with Askama's HTML escaper.
    ///
    /// This is the default constructor: any value - a table cell, a badge
    /// label, a section title - is safe to interpolate.
    #[must_use]
    pub fn text(value: impl fmt::Display) -> Self {
        let text = value.to_string();
        match askama::filters::escape(&text, askama::filters::Html) {
            Ok(safe) => Self(safe.to_string()),
            // The HTML escaper is infallible: its error type is `Infallible`.
            Err(never) => match never {},
        }
    }

    /// Marks `value` as trusted markup, inserted without escaping.
    ///
    /// This is the only door for raw HTML in the kit; every other helper
    /// escapes. Never pass request-derived or user-controlled data here -
    /// build it with [`Html::text`] instead.
    #[must_use]
    pub fn raw(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

impl fmt::Display for Html {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

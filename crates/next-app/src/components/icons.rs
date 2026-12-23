//! The icons, and the round buttons that carry them.
//!
//! They are drawn here rather than typed as characters ("✎", "🗑", "⌄"): a character comes from whatever
//! font the device has, so its size, weight and even its colour changed from one phone to the next.

use dioxus::prelude::*;

/// Every icon of the interface, on a 24 × 24 grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Back,
    Play,
    Stop,
    Edit,
    Delete,
    /// Points down; the stylesheet turns it when what it opens is closed.
    Chevron,
    Up,
    Down,
    More,
    Plus,
    Refresh,
    Check,
    Cross,
    File,
}

impl Glyph {
    /// The outline, stroked with the current colour.
    fn path(self) -> &'static str {
        match self {
            Glyph::Back => "M20 12H4.5M11 5l-7 7 7 7",
            Glyph::Play => "M8 5.6v12.8a.6.6 0 0 0 .92.5l9.9-6.4a.6.6 0 0 0 0-1L8.92 5.1A.6.6 0 0 0 8 5.6z",
            Glyph::Stop => "M8 7h8a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z",
            Glyph::Edit => "M4 20l.9-4.1L16.2 4.6a1.9 1.9 0 0 1 2.7 0l.5.5a1.9 1.9 0 0 1 0 2.7L8.1 19.1 4 20zM14 6.8l3.2 3.2",
            Glyph::Delete => {
                "M4.5 7h15M9.5 7V4.8a.8.8 0 0 1 .8-.8h3.4a.8.8 0 0 1 .8.8V7M6.5 7l.8 11.6A1.5 1.5 0 0 0 8.8 20h6.4a1.5 1.5 0 0 0 1.5-1.4L17.5 7M10.3 11v5M13.7 11v5"
            }
            Glyph::Chevron => "M6 9.5l6 6 6-6",
            Glyph::Up => "M12 19.5V5M5.5 11.5L12 5l6.5 6.5",
            Glyph::Down => "M12 4.5V19M5.5 12.5L12 19l6.5-6.5",
            Glyph::More => "M12 5.5v.01M12 12v.01M12 18.5v.01",
            Glyph::Plus => "M12 5v14M5 12h14",
            Glyph::Refresh => "M19.5 12a7.5 7.5 0 1 1-2.2-5.3L19.5 9M19.5 4.5V9H15",
            Glyph::Check => "M5 12.5l4.7 4.7L19 7.5",
            Glyph::Cross => "M6.5 6.5l11 11M17.5 6.5l-11 11",
            Glyph::File => "M13.5 4H7.5A1.5 1.5 0 0 0 6 5.5v13A1.5 1.5 0 0 0 7.5 20h9a1.5 1.5 0 0 0 1.5-1.5V8.5L13.5 4zM13.5 4v4.5H18",
        }
    }

    /// Solid shapes are filled; the others are lines.
    fn class(self) -> &'static str {
        match self {
            Glyph::Play | Glyph::Stop => "icon solid",
            Glyph::More => "icon dots",
            _ => "icon",
        }
    }
}

/// An icon, at the size of the text around it. It says nothing to a screen reader: the button does.
#[component]
pub fn Icon(glyph: Glyph) -> Element {
    rsx! {
        svg { class: glyph.class(), view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: glyph.path() }
        }
    }
}

/// How much a round button stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    /// No background until it is touched.
    #[default]
    Plain,
    /// A soft background: an action worth noticing.
    Tonal,
    /// The accent colour: what the card is for.
    Primary,
    /// Takes something away; turns red when touched.
    Danger,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Tone::Plain => "icon-button",
            Tone::Tonal => "icon-button tonal-icon",
            Tone::Primary => "icon-button primary-icon",
            Tone::Danger => "icon-button danger-icon",
        }
    }
}

/// A round button holding a single icon. `label` is what a screen reader announces.
#[component]
pub fn IconButton(
    glyph: Glyph,
    label: String,
    on_click: EventHandler<()>,
    #[props(default)] tone: Tone,
    #[props(default)] disabled: bool,
    /// Turns the icon a quarter back: a [`Glyph::Chevron`] whose content is hidden.
    #[props(default)]
    folded: bool,
) -> Element {
    let folded = if folded { " folded" } else { "" };
    rsx! {
        button {
            class: "{tone.class()}{folded}",
            aria_label: "{label}",
            title: "{label}",
            disabled,
            onclick: move |_| on_click.call(()),
            Icon { glyph }
        }
    }
}

//! The "block" look of a nested row, and the sideways scrolling that goes with it.

use dioxus::prelude::*;

/// The horizontal offset one level of nesting adds: the width of one rail.
pub const RAIL_WIDTH_PX: f64 = 14.0;

/// The width below which a nested card stops shrinking. As long as the indentation leaves the card at
/// least this much, nothing changes; past that the card keeps this width and the list scrolls sideways.
/// This is what makes a depth limit unnecessary: a deep step stays as readable as a root one.
pub const MIN_CARD_WIDTH_PX: f64 = 320.0;

/// The width of a row `depth` levels deep, knowing `available` is the free width on screen (margins
/// taken off). A card is never forced past the screen at the root: the minimum is capped at `available`.
pub fn block_row_width(depth: usize, available: f64) -> f64 {
    let indented = RAIL_WIDTH_PX * depth as f64 + MIN_CARD_WIDTH_PX.min(available);
    available.max(indented)
}

/// Keeps the bar of a [`BlockScroll`] in step with what it scrolls.
const SCROLL_BAR: &str = include_str!("../../assets/scroll-bar.js");

/// The list of blocks: it scrolls both ways, with a bar at the bottom of the screen for the sideways
/// part. `depth` is that of its deepest row, which is what may make it wider than the screen.
///
/// The bar is drawn here because a phone's own shows only while the finger moves, says nothing before
/// that, and cannot be grabbed. Following the scroll is left to a script in the page: on Android every
/// event sent to Rust crosses over to another thread and back, and the bar would trail the finger.
#[component]
pub fn BlockScroll(depth: usize, children: Element) -> Element {
    // The rows' own minimum; the stylesheet stretches them to the screen when it is wider.
    let width = block_row_width(depth, MIN_CARD_WIDTH_PX);
    rsx! {
        div { class: "blocks-frame", onmounted: move |_| { document::eval(SCROLL_BAR); },
            div { class: "blocks",
                div { class: "blocks-content", style: "min-width: {width}px;", {children} }
            }
            div { class: "scroll-bar", aria_hidden: "true", hidden: true,
                div { class: "thumb" }
            }
        }
    }
}

/// One row of the block list: the coloured rails on the left, the content offset to their right.
#[component]
pub fn BlockRow(depth: usize, children: Element) -> Element {
    rsx! {
        div { class: "block-row",
            div { class: "rails",
                for level in 0..depth {
                    i { key: "{level}" }
                }
            }
            div {
                class: "content",
                style: "margin-left: {depth as f64 * RAIL_WIDTH_PX}px;",
                {children}
            }
        }
    }
}

/// A row that **stays put** while the list scrolls sideways, at the width of the screen: the header
/// fields, the section titles, the messages. Only the block rows move.
#[component]
pub fn Pinned(children: Element) -> Element {
    rsx! {
        div { class: "pinned", {children} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_row_never_exceeds_the_screen() {
        assert_eq!(block_row_width(0, 360.0), 360.0);
        assert_eq!(block_row_width(0, 200.0), 200.0);
    }

    #[test]
    fn a_shallow_row_still_fits_the_screen() {
        // 2 × 14 + 320 = 348 < 360: nothing scrolls yet.
        assert_eq!(block_row_width(2, 360.0), 360.0);
    }

    #[test]
    fn a_deep_row_keeps_a_readable_card_and_scrolls() {
        // 5 × 14 + 320 = 390 > 360: the row grows past the screen instead of squeezing the card.
        assert_eq!(block_row_width(5, 360.0), 390.0);
    }

    #[test]
    fn a_narrow_screen_caps_the_card_width() {
        // 3 × 14 + 200 = 242 on a 200 px screen: the card is capped, the rails still shift it.
        assert_eq!(block_row_width(3, 200.0), 242.0);
    }
}

//! Drawing one series. **No statistics here**: the bounds and the axis labels come from the BI layer;
//! this only turns values into coordinates.

use dioxus::prelude::*;
use next_core::bi::ChartData;
use next_core::model::ChartKind;

/// The SVG viewport. The element is stretched by CSS, so these are only the drawing's own units.
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 140.0;
/// The smallest bar still reads as a bar.
const MIN_BAR: f64 = 4.0;

#[component]
pub fn SeriesChart(chart: ChartData) -> Element {
    let count = chart.points.len();
    if count == 0 || chart.kind == ChartKind::None {
        return rsx! {};
    }
    let range = if chart.max > chart.min {
        chart.max - chart.min
    } else {
        1.0
    };
    let y_of = |value: f64| HEIGHT - ((value - chart.min) / range) * HEIGHT;

    let line = (chart.kind == ChartKind::Line).then(|| {
        let step = if count > 1 { WIDTH / (count - 1) as f64 } else { 0.0 };
        let path = chart
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let command = if index == 0 { "M" } else { "L" };
                format!("{command}{:.2},{:.2}", index as f64 * step, y_of(point.value))
            })
            .collect::<Vec<_>>()
            .join(" ");
        let dots: Vec<(f64, f64)> = chart
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| (index as f64 * step, y_of(point.value)))
            .collect();
        (path, dots)
    });

    let bars: Vec<(f64, f64, f64)> = if chart.kind == ChartKind::Bars {
        let slot = WIDTH / count as f64;
        let bar_width = slot * 0.7;
        chart
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let top = y_of(point.value).min(HEIGHT - MIN_BAR);
                (index as f64 * slot + (slot - bar_width) / 2.0, top, bar_width)
            })
            .collect()
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "column", style: "gap: 0.125rem;",
            div { class: "axis", "{chart.max_label}" }
            svg {
                class: "chart",
                view_box: "0 0 {WIDTH} {HEIGHT}",
                preserve_aspect_ratio: "none",
                line { class: "grid", x1: "0", y1: "0", x2: "{WIDTH}", y2: "0" }
                line { class: "grid", x1: "0", y1: "{HEIGHT}", x2: "{WIDTH}", y2: "{HEIGHT}" }
                match line {
                    Some((path, dots)) => rsx! {
                        path { class: "line", d: "{path}" }
                        for (index , (x , y)) in dots.into_iter().enumerate() {
                            circle { key: "{index}", class: "point", cx: "{x}", cy: "{y}", r: "4" }
                        }
                    },
                    None => rsx! {},
                }
                for (index , (x , top , width)) in bars.into_iter().enumerate() {
                    rect {
                        key: "{index}",
                        class: "bar",
                        x: "{x}",
                        y: "{top}",
                        width: "{width}",
                        height: "{HEIGHT - top}",
                    }
                }
            }
            div { class: "axis", "{chart.min_label}" }
            div { class: "row between axis",
                span { "{chart.first_label}" }
                span { "{chart.last_label}" }
            }
        }
    }
}

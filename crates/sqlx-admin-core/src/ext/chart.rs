//! Inline SVG charts with an accessible data table.
//!
//! Every chart is one [`ChartData`] rendered twice from the same points: the
//! SVG picture and the table inside a `<details>` disclosure. Labels cross
//! into markup through [`Html::text`](crate::ext::Html::text), so a hostile
//! label stays inert in both outputs, and no chart adds a dependency.

use super::Html;

/// One labeled value in a chart.
#[derive(Debug, Clone, PartialEq)]
pub struct DataPoint {
    label: String,
    value: f64,
}

impl DataPoint {
    /// The point label, as given.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The point value.
    #[must_use]
    pub fn value(&self) -> f64 {
        self.value
    }
}

/// The data one chart renders: a title and its points, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartData {
    title: String,
    points: Vec<DataPoint>,
}

impl ChartData {
    /// Creates an empty chart titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            points: Vec::new(),
        }
    }

    /// Appends one labeled value.
    #[must_use]
    pub fn point(mut self, label: impl Into<String>, value: f64) -> Self {
        self.points.push(DataPoint {
            label: label.into(),
            value,
        });
        self
    }

    /// The chart title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The chart points, in order.
    #[must_use]
    pub fn points(&self) -> &[DataPoint] {
        &self.points
    }

    /// Renders the chart as inline SVG plus its accessible data table.
    ///
    /// The SVG and the table are both generated from [`ChartData::points`],
    /// so the picture and the table can never disagree. A chart with no
    /// points renders the documented empty-state sentence instead of an
    /// empty SVG.
    #[must_use]
    pub fn render(&self, kind: ChartKind) -> Html {
        if self.points.is_empty() {
            return Html::raw(format!(
                r#"<p class="muted">{}</p>"#,
                Html::text("No data to chart.")
            ));
        }
        let title = Html::text(&self.title);
        let picture = match kind {
            ChartKind::Bar => self.bars(),
            ChartKind::Line => self.line(false),
            ChartKind::Sparkline => self.line(true),
            ChartKind::Donut => self.donut(),
        };
        let mut rendered = String::new();
        push(&mut rendered, format_args!(r#"<figure class="chart">"#));
        push(
            &mut rendered,
            format_args!(
                r#"<svg role="img" aria-label="{title}" viewBox="0 0 320 160"><title>{title}</title>"#
            ),
        );
        rendered.push_str(&picture);
        push(
            &mut rendered,
            format_args!("</svg><figcaption><details><summary>Show data table</summary>"),
        );
        rendered.push_str(&self.table());
        push(
            &mut rendered,
            format_args!("</details></figcaption></figure>"),
        );
        Html::raw(rendered)
    }

    /// The largest value, floored at zero (the scale of every shape).
    fn max_value(&self) -> f64 {
        self.points
            .iter()
            .map(DataPoint::value)
            .fold(0.0_f64, f64::max)
            .max(0.0)
    }

    /// One vertical bar per point, scaled to the largest value.
    fn bars(&self) -> String {
        let max = self.max_value();
        let slot = 272.0_f64 / count_f64(self.points.len());
        let width = slot * 0.6_f64;
        let mut rendered = String::from(BASELINE_LINE);
        for (index, point) in self.points.iter().enumerate() {
            let height = plot_height(max, point.value);
            let x = 24.0_f64 + slot * count_f64(index) + slot * 0.2_f64;
            let y = 120.0_f64 - height;
            push(
                &mut rendered,
                format_args!(
                    r#"<rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" fill="currentColor"><title>{}</title></rect>"#,
                    Html::text(format_args!("{}: {}", point.label, point.value))
                ),
            );
        }
        rendered
    }

    /// One polyline across the points; the sparkline drops the baseline.
    fn line(&self, sparkline: bool) -> String {
        let max = self.max_value();
        let count = count_f64(self.points.len());
        let step = if self.points.len() > 1 {
            272.0_f64 / (count - 1.0_f64)
        } else {
            0.0_f64
        };
        let mut coordinates = String::new();
        for (index, point) in self.points.iter().enumerate() {
            let x = 24.0_f64 + step * count_f64(index);
            let y = 120.0_f64 - plot_height(max, point.value);
            if !coordinates.is_empty() {
                coordinates.push(' ');
            }
            push(&mut coordinates, format_args!("{x:.1},{y:.1}"));
        }
        let (baseline, stroke) = if sparkline {
            ("", "4")
        } else {
            (BASELINE_LINE, "2")
        };
        format!(
            r#"{baseline}<polyline points="{coordinates}" fill="none" stroke="currentColor" stroke-width="{stroke}"></polyline>"#
        )
    }

    /// Proportional ring segments; a zero total renders the empty ring.
    fn donut(&self) -> String {
        const RADIUS: f64 = 56.0;
        let circumference = 2.0_f64 * std::f64::consts::PI * RADIUS;
        let total = self
            .points
            .iter()
            .map(DataPoint::value)
            .map(|value| value.max(0.0))
            .fold(0.0_f64, |sum, value| sum + value);
        let mut rendered = String::from(
            r#"<circle class="chart-ring" cx="160" cy="80" r="56" fill="none" stroke="currentColor" stroke-width="20" opacity="0.15"></circle>"#,
        );
        if total <= 0.0_f64 {
            return rendered;
        }
        let opacities = ["1", "0.6", "0.3"];
        let mut offset = 0.0_f64;
        for (index, point) in self.points.iter().enumerate() {
            let length = (point.value.max(0.0) / total) * circumference;
            let rest = circumference - length;
            let opacity = opacities
                .get(index.checked_rem(opacities.len()).unwrap_or(0))
                .unwrap_or(&"1");
            let dash_offset = -offset;
            push(
                &mut rendered,
                format_args!(
                    r#"<circle cx="160" cy="80" r="56" fill="none" stroke="currentColor" stroke-width="20" stroke-dasharray="{length:.1} {rest:.1}" stroke-dashoffset="{dash_offset:.1}" opacity="{opacity}"><title>{}</title></circle>"#,
                    Html::text(format_args!("{}: {}", point.label, point.value))
                ),
            );
            offset += length;
        }
        rendered
    }

    /// The data table: the same points as the picture, with scoped headers.
    fn table(&self) -> String {
        let mut rows = String::new();
        for point in &self.points {
            push(
                &mut rows,
                format_args!(
                    r#"<tr><th scope="row">{}</th><td>{}</td></tr>"#,
                    Html::text(&point.label),
                    Html::text(point.value)
                ),
            );
        }
        format!(
            r#"<table><caption>{}</caption><thead><tr><th scope="col">Label</th><th scope="col">Value</th></tr></thead><tbody>{rows}</tbody></table>"#,
            Html::text(&self.title)
        )
    }
}

/// The baseline every non-sparkline chart draws.
const BASELINE_LINE: &str = r#"<line class="chart-baseline" x1="24" y1="120" x2="296" y2="120" stroke="currentColor" opacity="0.3"></line>"#;

/// The height of `value` in the plot area; zero when the scale is flat.
///
/// A zero or negative maximum (all values zero or negative) maps every
/// point to the baseline instead of dividing by zero.
fn plot_height(max: f64, value: f64) -> f64 {
    if max <= 0.0_f64 {
        return 0.0;
    }
    (value.max(0.0) / max) * 96.0
}

/// A point count as an `f64`, saturating instead of wrapping.
fn count_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Appends formatted markup to `output`.
///
/// Writing into a `String` cannot fail, so the infallible `fmt::Result` is
/// dropped here once instead of at every call site.
fn push(output: &mut String, args: std::fmt::Arguments<'_>) {
    output.push_str(&args.to_string());
}

/// The shape a [`ChartData`] renders as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartKind {
    /// Vertical bars, one per point.
    #[default]
    Bar,
    /// One connected line across the points.
    Line,
    /// A compact line without the baseline.
    Sparkline,
    /// Proportional ring segments.
    Donut,
}

#[cfg(test)]
mod tests {
    use super::{ChartData, ChartKind};

    fn rendered(chart: &ChartData, kind: ChartKind) -> String {
        chart.render(kind).to_string()
    }

    fn three_points() -> ChartData {
        ChartData::new("Traffic")
            .point("January", 12.0)
            .point("February", 30.0)
            .point("March", 18.0)
    }

    /// The `points` attribute of the first polyline.
    fn polyline_points(html: &str) -> String {
        let start = html
            .find("points=\"")
            .expect("the polyline has a points attribute")
            .saturating_add("points=\"".len());
        let rest = html.get(start..).expect("the attribute survives slicing");
        let end = rest.find('"').expect("the attribute closes");
        rest.get(..end)
            .expect("the prefix is a boundary")
            .to_owned()
    }

    #[test]
    fn a_bar_chart_renders_one_rect_per_point() {
        let html = rendered(&three_points(), ChartKind::Bar);
        assert!(html.contains(r#"<svg role="img""#), "{html}");
        assert_eq!(html.matches("<rect").count(), 3, "{html}");
        assert_eq!(html.matches("</svg>").count(), 1, "{html}");
    }

    #[test]
    fn a_line_chart_renders_one_polyline_with_a_coordinate_per_point() {
        let html = rendered(&three_points(), ChartKind::Line);
        assert_eq!(html.matches("<polyline").count(), 1, "{html}");
        assert_eq!(
            polyline_points(&html).split_whitespace().count(),
            3,
            "{html}"
        );
        // The sparkline keeps the line but drops the baseline.
        let sparkline = rendered(&three_points(), ChartKind::Sparkline);
        assert!(sparkline.contains("stroke-width=\"4\""), "{sparkline}");
        assert!(!sparkline.contains("chart-baseline"), "{sparkline}");
        assert!(html.contains("chart-baseline"), "{html}");
    }

    #[test]
    fn a_zero_total_donut_renders_the_empty_ring_without_nan() {
        let chart = ChartData::new("Shares").point("Nobody", 0.0);
        let html = rendered(&chart, ChartKind::Donut);
        assert!(html.contains("<circle"), "{html}");
        assert!(!html.contains("NaN"), "{html}");
        assert!(!html.contains("inf"), "{html}");
    }

    #[test]
    fn the_data_table_mirrors_the_svg_points() {
        let html = rendered(&three_points(), ChartKind::Bar);
        let svg = html.split("</svg>").next().expect("the svg renders");
        let table = html
            .split("<table>")
            .nth(1)
            .expect("the data table renders");
        assert_eq!(table.matches("<tr>").count(), 4, "{table}");
        for (label, value) in [("January", "12"), ("February", "30"), ("March", "18")] {
            assert!(svg.contains(label), "svg misses {label}: {svg}");
            assert!(table.contains(label), "table misses {label}: {table}");
            assert!(svg.contains(value), "svg misses {value}: {svg}");
            assert!(
                table.contains(&format!("<td>{value}</td>")),
                "table misses {value}: {table}"
            );
        }
    }

    #[test]
    fn a_hostile_label_is_escaped_in_the_svg_and_the_table() {
        let chart =
            ChartData::new("<script>title</script>").point("<script>alert(1)</script>", 1.0);
        let html = rendered(&chart, ChartKind::Bar);
        assert!(!html.contains("<script>"), "{html}");
        let svg = html.split("</svg>").next().expect("the svg renders");
        let table = html
            .split("<table>")
            .nth(1)
            .expect("the data table renders");
        assert!(svg.contains("&#60;script&#62;"), "{svg}");
        assert!(table.contains("&#60;script&#62;"), "{table}");
    }

    #[test]
    fn empty_data_renders_the_empty_state_sentence() {
        let html = rendered(&ChartData::new("Nothing"), ChartKind::Line);
        assert!(html.contains("No data to chart."), "{html}");
        assert!(!html.contains("<svg"), "{html}");
    }
}

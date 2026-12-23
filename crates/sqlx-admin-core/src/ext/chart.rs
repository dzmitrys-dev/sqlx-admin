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
    #[must_use]
    pub fn render(&self, _kind: ChartKind) -> Html {
        Html::text("")
    }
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

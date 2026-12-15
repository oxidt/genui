use oxidt_genui::charts::{Band, Chart, Interval, Series};

fn lines(values: Vec<Option<f64>>) -> Chart {
    Chart::Lines {
        title: "<Latency>".into(),
        unit: "ms".into(),
        labels: vec!["08".into(), "09".into(), "10".into()],
        series: vec![Series {
            label: "p95".into(),
            values,
        }],
    }
}

fn waterfall(end_ns: u64) -> Chart {
    Chart::Waterfall {
        title: "Run".into(),
        duration_ns: 100,
        intervals: vec![Interval {
            label: "<tool>".into(),
            detail: "A & B".into(),
            depth: 1,
            start_ns: 10,
            end_ns,
            failed: true,
        }],
    }
}

#[test]
fn rejects_mismatched_nonfinite_and_out_of_bounds_data() {
    assert!(!lines(vec![Some(1.0)]).valid());
    assert!(!lines(vec![None; 3]).valid());
    assert!(!lines(vec![Some(f64::INFINITY); 3]).valid());
    assert!(!waterfall(9).valid());
    assert!(!waterfall(101).valid());
    assert!(waterfall(10).valid());
    assert!(
        !Chart::Heatmap {
            title: String::new(),
            labels: vec!["x".into()],
            bands: vec![Band {
                label: "y".into(),
                counts: vec![]
            }]
        }
        .valid()
    );
}

#[cfg(feature = "topcoat")]
#[tokio::test]
async fn charts_escape_text_keep_gaps_and_only_link_nonempty_local_cells() {
    use topcoat::{context::Cx, view::ViewExt};
    async fn html(chart: Chart) -> String {
        let wire = serde_json::to_string(&chart).unwrap();
        let cx = Cx::new();
        oxidt_genui::topcoat::chart_card(&cx, serde_json::from_str(&wire).unwrap(), |col, _| {
            Some(match col {
                0 => "/runs?slow=1".into(),
                1 => "//external.invalid".into(),
                _ => "/empty".into(),
            })
        })
        .single()
        .await
        .unwrap()
        .render(&cx)
    }
    let plot = html(lines(vec![Some(2.0), None, Some(3.0)])).await;
    assert!(
        plot.contains("&lt;Latency&gt;") && plot.contains("h0M"),
        "{plot}"
    );
    assert!(plot.contains("viewBox="));
    let heat = html(Chart::Heatmap {
        title: "Runs".into(),
        labels: vec!["x".into(); 3],
        bands: vec![Band {
            label: "y".into(),
            counts: vec![8, 2, 0],
        }],
    })
    .await;
    assert!(
        heat.contains("/runs?slow=1")
            && !heat.contains("external.invalid")
            && !heat.contains("/empty")
    );
    let edge = |source: &str, target: &str| oxidt_genui::charts::Dependency {
        source: source.into(),
        target: target.into(),
        metric: "42 ms".into(),
        detail: "10 calls".into(),
        highlighted: source == "worker",
        selected: target == "<db>",
    };
    let map = html(Chart::Dependencies {
        title: "Services".into(),
        edges: vec![
            edge("api", "worker"),
            edge("worker", "api"),
            edge("api", "<db>"),
        ],
    })
    .await;
    assert_eq!(map.matches("class=\"gu-fan\"").count(), 2);
    assert!(
        map.contains("&lt;db&gt;")
            && map.contains("aria-current")
            && map.contains("data-highlight")
    );
    assert!(map.contains("/runs?slow=1") && !map.contains("external.invalid"));
    assert!(map.find("/empty").unwrap() < map.find("data-highlight").unwrap());
    let rows = html(waterfall(50)).await;
    for text in [
        "<details",
        "data-failed",
        "&lt;tool&gt;",
        "A &amp; B",
        "left:10.00000%",
        "width:40.00000%",
    ] {
        assert!(rows.contains(text), "{text}: {rows}");
    }
}

//! Dashboards: every widget computed and formatted on the BI side.
//!
//! Ported from `DashboardEvaluatorTest.kt`.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use next_core::bi::{BiRepository, DashboardEvaluator, DashboardValidator};
use next_core::model::{ChartKind, Dashboard, DashboardFilters, Widget, WidgetType};
use next_core::testutil::InMemoryBiRepository;
use next_core::time::{FixedClock, Timestamps};

fn now() -> DateTime<Utc> {
    "2026-11-28T12:00:00Z".parse().expect("now")
}

fn clock() -> Arc<FixedClock> {
    Arc::new(FixedClock::at_millis(now().timestamp_millis()))
}

/// One run an hour before `now`, the oldest first; `T_DETECT` = `T0` + `reaction_ms`.
async fn repo_with_runs(reaction_ms: &[i64]) -> Arc<InMemoryBiRepository> {
    let repo = Arc::new(InMemoryBiRepository::new());
    for (index, ms) in reaction_ms.iter().enumerate() {
        let t0 = now() - TimeDelta::seconds(3600 * (reaction_ms.len() - index) as i64);
        let variables = BTreeMap::from([
            ("T0".to_string(), Timestamps::format_default(t0)),
            (
                "T_DETECT".to_string(),
                Timestamps::format_default(t0 + TimeDelta::milliseconds(*ms)),
            ),
            ("SCORE".to_string(), (index * 10).to_string()),
        ]);
        repo.record_run("act", t0.timestamp_millis(), variables)
            .await
            .expect("record");
    }
    repo
}

fn dashboard() -> Dashboard {
    Dashboard {
        widgets: vec![
            Widget::of(WidgetType::Summary),
            Widget {
                chart: ChartKind::Line,
                ..Widget::of(WidgetType::Intervals)
            },
            Widget {
                title: "Temps de réaction".to_string(),
                from_variable: Some("T0".to_string()),
                to_variable: Some("T_DETECT".to_string()),
                chart: ChartKind::Bars,
                ..Widget::of(WidgetType::Delta)
            },
            Widget {
                variable: Some("SCORE".to_string()),
                ..Widget::of(WidgetType::Variable)
            },
            Widget {
                variable: Some("ABSENT".to_string()),
                ..Widget::of(WidgetType::Variable)
            },
            // Incomplete on purpose: no variables at all.
            Widget::of(WidgetType::Delta),
        ],
        ..Dashboard::new("Réaction", "act")
    }
}

fn metric(widget: &next_core::bi::WidgetResult, label: &str) -> String {
    widget
        .metrics
        .iter()
        .find(|metric| metric.label == label)
        .unwrap_or_else(|| panic!("mesure « {label} » absente"))
        .value
        .clone()
}

#[tokio::test]
async fn every_widget_is_computed_and_formatted_on_the_bi_side() {
    let repo = repo_with_runs(&[500, 700, 900]).await;
    let result = DashboardEvaluator::with_clock(repo, clock())
        .evaluate(&dashboard())
        .await
        .expect("évaluation");

    assert_eq!(result.run_count, 3);
    assert_eq!(result.widgets.len(), 6);
    let reaction = &result.widgets[2];
    assert_eq!(metric(reaction, "Moyenne"), "700 ms");
    let chart = reaction.chart.as_ref().expect("un graphique");
    assert_eq!(chart.points.len(), 3);
    assert_eq!(chart.min_label, "500 ms");
    assert_eq!(metric(&result.widgets[3], "Moyenne"), "10,00");
    assert!(result.widgets[4]
        .note
        .as_ref()
        .expect("une note")
        .contains("Aucune valeur"));
    assert!(result.widgets[5]
        .note
        .as_ref()
        .expect("une note")
        .contains("incomplet"));
}

#[tokio::test]
async fn the_last_n_runs_and_since_n_days_filters_are_applied() {
    // Runs at -4 h, -3 h, -2 h and -1 h.
    let repo = repo_with_runs(&[100, 200, 300, 400]).await;

    let last_two = DashboardEvaluator::with_clock(Arc::clone(&repo) as Arc<dyn BiRepository>, clock())
        .evaluate(&Dashboard {
            filters: DashboardFilters {
                last_runs: Some(2),
                since_days: None,
            },
            ..dashboard()
        })
        .await
        .expect("évaluation");
    assert_eq!(last_two.run_count, 2);

    let within_a_day = DashboardEvaluator::with_clock(Arc::clone(&repo) as Arc<dyn BiRepository>, clock())
        .evaluate(&Dashboard {
            filters: DashboardFilters {
                last_runs: None,
                since_days: Some(1),
            },
            ..dashboard()
        })
        .await
        .expect("évaluation");
    assert_eq!(within_a_day.run_count, 4, "tous dans les dernières 24 h");

    let old = (now() - TimeDelta::seconds(10 * 86_400)).timestamp_millis();
    repo.record_run("act", old, BTreeMap::from([("T0".to_string(), "x".to_string())]))
        .await
        .expect("record");
    let everything = DashboardEvaluator::with_clock(Arc::clone(&repo) as Arc<dyn BiRepository>, clock())
        .evaluate(&dashboard())
        .await
        .expect("évaluation");
    assert_eq!(everything.run_count, 5);
    let recent = DashboardEvaluator::with_clock(repo, clock())
        .evaluate(&Dashboard {
            filters: DashboardFilters {
                last_runs: None,
                since_days: Some(1),
            },
            ..dashboard()
        })
        .await
        .expect("évaluation");
    assert_eq!(recent.run_count, 4);
}

#[tokio::test]
async fn with_no_run_nothing_breaks() {
    let result = DashboardEvaluator::with_clock(Arc::new(InMemoryBiRepository::new()), clock())
        .evaluate(&dashboard())
        .await
        .expect("évaluation");

    assert_eq!(result.run_count, 0);
    assert!(result.widgets[2].chart.is_none());
}

#[tokio::test]
async fn the_text_summary_is_usable_by_another_service() {
    let repo = repo_with_runs(&[500, 700, 900]).await;
    let result = DashboardEvaluator::with_clock(repo, clock())
        .evaluate(&dashboard())
        .await
        .expect("évaluation");

    assert!(result
        .summary_text()
        .contains("Temps de réaction: Mesures 3, Moyenne 700 ms"));
}

#[test]
fn validating_a_dashboard() {
    let known = vec!["act".to_string()];
    let four_widgets = Dashboard {
        widgets: dashboard().widgets.into_iter().take(4).collect(),
        ..dashboard()
    };
    assert!(DashboardValidator::validate(&four_widgets, &known).is_empty());

    let issues = DashboardValidator::validate(
        &Dashboard {
            name: String::new(),
            activity_id: "zzz".to_string(),
            filters: DashboardFilters {
                last_runs: Some(0),
                since_days: None,
            },
            widgets: vec![Widget::of(WidgetType::Delta), Widget::of(WidgetType::Variable)],
            ..Dashboard::new("", "zzz")
        },
        &known,
    );
    assert_eq!(issues.len(), 5, "{issues:?}");
}

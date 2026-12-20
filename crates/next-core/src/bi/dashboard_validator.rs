//! Static validation of a dashboard before saving.

use crate::model::{Dashboard, WidgetType};

/// Validates dashboards.
pub struct DashboardValidator;

impl DashboardValidator {
    /// The problems that prevent saving `dashboard`, in display order.
    pub fn validate(dashboard: &Dashboard, known_activity_ids: &[String]) -> Vec<String> {
        let mut issues = Vec::new();
        if dashboard.name.trim().is_empty() {
            issues.push("Le nom du dashboard est obligatoire.".to_string());
        }
        if dashboard.activity_id.trim().is_empty() {
            issues.push("Choisissez l'activity à analyser.".to_string());
        } else if !known_activity_ids.contains(&dashboard.activity_id) {
            issues.push("L'activity sélectionnée n'existe plus.".to_string());
        }
        if let Some(last_runs) = dashboard.filters.last_runs {
            if last_runs <= 0 {
                issues.push("« N derniers runs » doit être positif.".to_string());
            }
        }
        if let Some(since_days) = dashboard.filters.since_days {
            if since_days <= 0 {
                issues.push("« Depuis N jours » doit être positif.".to_string());
            }
        }
        for (index, widget) in dashboard.widgets.iter().enumerate() {
            let n = index + 1;
            match widget.widget_type {
                WidgetType::Delta => {
                    let missing = widget.from_variable.as_deref().unwrap_or("").trim().is_empty()
                        || widget.to_variable.as_deref().unwrap_or("").trim().is_empty();
                    if missing {
                        issues.push(format!(
                            "Widget {n} : renseignez les variables de départ et d'arrivée."
                        ));
                    }
                }
                WidgetType::Variable => {
                    if widget.variable.as_deref().unwrap_or("").trim().is_empty() {
                        issues.push(format!("Widget {n} : renseignez la variable à analyser."));
                    }
                }
                _ => {}
            }
        }
        issues
    }
}

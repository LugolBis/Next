//! Static validation of an activity, before saving or running. Pure and testable.

use crate::expr::ExpressionParser;
use crate::model::Activity;
use crate::registry::ServiceRegistry;

use super::scope_walker::ScopeWalker;
use super::variable_name_list::VariableNameList;
use super::variable_resolver::VariableResolver;

/// A problem found in an activity. `step_id` names the step concerned (`None` = a global problem). A
/// warning does not prevent saving; an error does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub step_id: Option<String>,
    pub message: String,
    pub warning: bool,
}

impl ValidationIssue {
    fn error(step_id: Option<String>, message: impl Into<String>) -> Self {
        Self {
            step_id,
            message: message.into(),
            warning: false,
        }
    }
}

/// Validates an activity, nested blocks included. Nesting is not capped: the editor and the run screen
/// scroll horizontally when the blocks are too deep for the screen width.
pub struct ActivityValidator;

impl ActivityValidator {
    pub fn validate(activity: &Activity, registry: &ServiceRegistry) -> Vec<ValidationIssue> {
        let mut issues: Vec<ValidationIssue> = Vec::new();

        if activity.name.trim().is_empty() {
            issues.push(ValidationIssue::error(None, "Le nom de l'activity est obligatoire."));
        }

        let mut seen: Vec<&str> = Vec::new();
        for variable in &activity.variables {
            if !VariableResolver::is_valid_name(&variable.name) {
                issues.push(ValidationIssue::error(
                    None,
                    format!(
                        "Nom de variable invalide : « {} » (lettres, chiffres et _, sans commencer par un chiffre).",
                        variable.name
                    ),
                ));
            } else if seen.contains(&variable.name.as_str()) {
                issues.push(ValidationIssue::error(
                    None,
                    format!("Variable en double : {}", variable.name),
                ));
            } else {
                seen.push(&variable.name);
            }
        }

        ScopeWalker::walk(activity, registry, |visit| {
            let step_id = Some(visit.step.id.clone());
            let Some(service) = visit.service else {
                issues.push(ValidationIssue::error(
                    step_id,
                    format!("Service inconnu : « {} ».", visit.step.service_id),
                ));
                return;
            };

            for spec in service.parameters() {
                let raw = match visit
                    .step
                    .param(&spec.name)
                    .map(str::to_string)
                    .or(spec.default_value.clone())
                {
                    Some(raw) => raw,
                    None => {
                        if spec.required {
                            issues.push(ValidationIssue::error(
                                step_id.clone(),
                                format!("Paramètre obligatoire manquant : {}.", spec.name),
                            ));
                        }
                        continue;
                    }
                };

                let referenced: Vec<String> = if spec.expression {
                    match ExpressionParser::parse(&raw) {
                        Ok(expr) => ExpressionParser::variables(&expr).into_iter().collect(),
                        Err(e) => {
                            issues.push(ValidationIssue::error(
                                step_id.clone(),
                                format!("Expression invalide ({}) : {e}", spec.name),
                            ));
                            Vec::new()
                        }
                    }
                } else if spec.expression_list {
                    match ExpressionParser::parse_list(&raw) {
                        Ok(list) => {
                            let mut names: Vec<String> = Vec::new();
                            for expr in &list {
                                for name in ExpressionParser::variables(expr) {
                                    if !names.contains(&name) {
                                        names.push(name);
                                    }
                                }
                            }
                            names
                        }
                        Err(e) => {
                            issues.push(ValidationIssue::error(
                                step_id.clone(),
                                format!("Expression invalide ({}) : {e}", spec.name),
                            ));
                            Vec::new()
                        }
                    }
                } else if spec.variable_list {
                    VariableNameList::parse(&raw)
                } else {
                    VariableResolver::referenced_variables(&raw).into_iter().collect()
                };

                for name in referenced.iter().filter(|name| !visit.visible.contains(*name)) {
                    issues.push(ValidationIssue::error(
                        step_id.clone(),
                        format!("Variable non définie : ${name} (paramètre {}).", spec.name),
                    ));
                }

                // A value from a fixed list is checked here only when it is literal (no `$variable`).
                if !spec.choices.is_empty()
                    && VariableResolver::referenced_variables(&raw).is_empty()
                    && !spec.choices.iter().any(|choice| choice == &raw)
                {
                    issues.push(ValidationIssue::error(
                        step_id.clone(),
                        format!(
                            "Valeur invalide pour {} : « {raw} » (attendu : {}).",
                            spec.name,
                            spec.choices.join(" · ")
                        ),
                    ));
                }
            }

            if let Some(output) = visit.step.output_variable.as_deref().filter(|v| !v.trim().is_empty()) {
                if !VariableResolver::is_valid_name(output) {
                    issues.push(ValidationIssue::error(
                        step_id.clone(),
                        format!("Nom de variable de sortie invalide : « {output} »."),
                    ));
                }
            }

            for check in service.validate(visit.step) {
                issues.push(ValidationIssue {
                    step_id: step_id.clone(),
                    message: check.message,
                    warning: check.warning,
                });
            }
        });

        issues
    }

    /// The issues that prevent saving (warnings excluded).
    pub fn blocking(issues: &[ValidationIssue]) -> Vec<&ValidationIssue> {
        issues.iter().filter(|issue| !issue.warning).collect()
    }
}

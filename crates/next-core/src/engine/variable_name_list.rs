//! Reads a list of variable *names* typed by the user.

use std::sync::OnceLock;

use regex::Regex;

/// Reads a list of variable names. Accepted shapes, mixable:
///  - a JSON array: `["$T0", "$T_DETECT"]`;
///  - a plain list: `T0, T_DETECT` or `$T0 $T_DETECT` or `${T0};${T_DETECT}`.
///
/// The `$` prefix and the braces are optional; order is kept and duplicates are dropped.
pub struct VariableNameList;

impl VariableNameList {
    /// The names `raw` mentions, in order, without duplicates.
    pub fn parse(raw: &str) -> Vec<String> {
        static NAME: OnceLock<Regex> = OnceLock::new();
        let regex = NAME.get_or_init(|| Regex::new(r"\$?\{?([A-Za-z_][A-Za-z0-9_]*)\}?").expect("valid regex"));
        let mut out: Vec<String> = Vec::new();
        for caps in regex.captures_iter(raw) {
            let name = caps[1].to_string();
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }
}

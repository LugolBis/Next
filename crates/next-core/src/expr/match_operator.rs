//! Comparison operators of a `case` (the `match` service).

use rust_decimal::Decimal;

use super::parser::{BinaryOp, Expr, UnaryOp};
use super::value::Value;

/// How many operands an operator takes, at most. `in` takes any number.
const UNBOUNDED: usize = usize::MAX;

/// A comparison operator of a `case`.
///
/// Each operator is *translated into an expression* ([`MatchOperator::predicate`]) and then evaluated by
/// [`super::ExpressionEvaluator`]: a `case` therefore follows exactly the same typing, implicit
/// conversion (`"5" == 5`) and comparison rules as the `condition` service, and has the same functions
/// (`contains`, `matches`, `time`, ...) available in its operands. Nothing is reimplemented here.
///
/// The operands are *expressions*: a literal (`5`, `"abc"`), a variable (`$LIMIT`) or a computation
/// (`$LIMIT * 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchOperator {
    Equals,
    NotEquals,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    /// `a, b`: `a <= value <= b`, bounds included; numbers, texts (alphabetical order) or dates.
    Between,
    /// `a, b, c...`: equal to one of the values (the `a|b|c)` of a Bash `case`).
    In,
    Contains,
    StartsWith,
    EndsWith,
    /// A regular expression over the *whole* text (like the `matches` function).
    Matches,
    /// Empty, or whitespace only. No operand.
    IsEmpty,
    /// A free test: the operand is a complete boolean expression (e.g. `$A > 3 && $B < 2`). Ignores the
    /// compared value.
    Expression,
}

impl MatchOperator {
    /// The identifier stored in the JSON (the editor's dropdown): never rename it.
    pub fn id(self) -> &'static str {
        match self {
            MatchOperator::Equals => "==",
            MatchOperator::NotEquals => "!=",
            MatchOperator::Less => "<",
            MatchOperator::LessOrEqual => "<=",
            MatchOperator::Greater => ">",
            MatchOperator::GreaterOrEqual => ">=",
            MatchOperator::Between => "between",
            MatchOperator::In => "in",
            MatchOperator::Contains => "contains",
            MatchOperator::StartsWith => "startsWith",
            MatchOperator::EndsWith => "endsWith",
            MatchOperator::Matches => "matches",
            MatchOperator::IsEmpty => "isEmpty",
            MatchOperator::Expression => "expression",
        }
    }

    /// The smallest number of operands this operator accepts.
    pub fn min_operands(self) -> usize {
        match self {
            MatchOperator::IsEmpty => 0,
            MatchOperator::Between => 2,
            _ => 1,
        }
    }

    /// The largest number of operands this operator accepts.
    pub fn max_operands(self) -> usize {
        match self {
            MatchOperator::IsEmpty => 0,
            MatchOperator::Between => 2,
            MatchOperator::In => UNBOUNDED,
            _ => 1,
        }
    }

    /// False if the test ignores the `match`'s compared value (`expression`: a free test).
    pub fn uses_subject(self) -> bool {
        self != MatchOperator::Expression
    }

    /// Every operator, in the order the dropdown lists them.
    pub const ALL: [MatchOperator; 14] = [
        MatchOperator::Equals,
        MatchOperator::NotEquals,
        MatchOperator::Less,
        MatchOperator::LessOrEqual,
        MatchOperator::Greater,
        MatchOperator::GreaterOrEqual,
        MatchOperator::Between,
        MatchOperator::In,
        MatchOperator::Contains,
        MatchOperator::StartsWith,
        MatchOperator::EndsWith,
        MatchOperator::Matches,
        MatchOperator::IsEmpty,
        MatchOperator::Expression,
    ];

    /// The identifiers, in display order.
    pub fn ids() -> Vec<&'static str> {
        Self::ALL.iter().map(|op| op.id()).collect()
    }

    /// Finds an operator by its identifier, ignoring surrounding spaces and case.
    pub fn from_id(id: &str) -> Option<MatchOperator> {
        let trimmed = id.trim();
        Self::ALL
            .iter()
            .copied()
            .find(|op| op.id().eq_ignore_ascii_case(trimmed))
    }

    /// A boolean expression, true when the test succeeds, comparing `subject` to `operands`.
    ///
    /// Returns `None` when the operand count is outside this operator's range; callers check it first
    /// with [`MatchOperator::arity_error`].
    pub fn predicate(self, subject: &Expr, operands: &[Expr]) -> Option<Expr> {
        if operands.len() < self.min_operands() || operands.len() > self.max_operands() {
            return None;
        }
        let compare = |op: BinaryOp, right: &Expr| Expr::binary(op, subject.clone(), right.clone());
        let call = |function: &str| Expr::call(function, vec![subject.clone(), operands[0].clone()]);
        Some(match self {
            MatchOperator::Equals => compare(BinaryOp::Equal, &operands[0]),
            MatchOperator::NotEquals => compare(BinaryOp::NotEqual, &operands[0]),
            MatchOperator::Less => compare(BinaryOp::Less, &operands[0]),
            MatchOperator::LessOrEqual => compare(BinaryOp::LessOrEqual, &operands[0]),
            MatchOperator::Greater => compare(BinaryOp::Greater, &operands[0]),
            MatchOperator::GreaterOrEqual => compare(BinaryOp::GreaterOrEqual, &operands[0]),
            MatchOperator::Between => Expr::binary(
                BinaryOp::And,
                compare(BinaryOp::GreaterOrEqual, &operands[0]),
                compare(BinaryOp::LessOrEqual, &operands[1]),
            ),
            MatchOperator::In => operands
                .iter()
                .map(|operand| compare(BinaryOp::Equal, operand))
                .reduce(|left, right| Expr::binary(BinaryOp::Or, left, right))
                .expect("at least one operand"),
            MatchOperator::Contains => call("contains"),
            MatchOperator::StartsWith => call("startsWith"),
            MatchOperator::EndsWith => call("endsWith"),
            MatchOperator::Matches => call("matches"),
            MatchOperator::IsEmpty => Expr::binary(
                BinaryOp::Equal,
                Expr::call("len", vec![Expr::call("trim", vec![subject.clone()])]),
                Expr::Lit(Value::Num(Decimal::ZERO)),
            ),
            MatchOperator::Expression => operands[0].clone(),
        })
    }

    /// Wraps `predicate` in a `!` when the case asks for it.
    pub fn negated(predicate: Expr) -> Expr {
        Expr::unary(UnaryOp::Not, predicate)
    }

    /// The error message when `count` operands do not suit this operator, otherwise `None`.
    pub fn arity_error(self, count: usize) -> Option<String> {
        let (min, max) = (self.min_operands(), self.max_operands());
        if count >= min && count <= max {
            return None;
        }
        let id = self.id();
        Some(if max == 0 {
            format!("« {id} » n'attend aucune valeur (reçu : {count})")
        } else if min == max {
            format!("« {id} » attend {min} valeur(s) séparée(s) par des virgules (reçu : {count})")
        } else {
            format!("« {id} » attend au moins {min} valeur(s) séparée(s) par des virgules (reçu : {count})")
        })
    }
}

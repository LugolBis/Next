//! The small expression language: casts, arithmetic, comparisons, text and date functions.

mod evaluator;
mod help;
mod match_operator;
mod parser;
mod value;

pub use evaluator::ExpressionEvaluator;
pub use help::EXPRESSION_HELP;
pub use match_operator::MatchOperator;
pub use parser::{BinaryOp, Expr, ExpressionParser, ExpressionSyntaxError, UnaryOp};
pub use value::{parse_decimal, Value};

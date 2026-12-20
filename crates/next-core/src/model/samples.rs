//! Demo activities offered on first launch, before anything has been saved.

use super::activity::{Activity, ServiceCall, Variable};

/// The demo activities the app seeds its storage with.
pub struct SampleActivities;

impl SampleActivities {
    /// Everything the app seeds on first launch.
    pub fn all() -> Vec<Activity> {
        let mut all = Self::demo();
        all.extend(Self::loop_demo());
        all.extend(Self::match_demo());
        all
    }

    /// The first demo: speak, wait for "next", then speak a variable back.
    pub fn demo() -> Vec<Activity> {
        vec![Activity {
            id: "demo-activity".into(),
            name: "Démo : dis « next »".into(),
            description: "Le speaker parle, le listener attend « next », puis le speaker répète la variable WORD."
                .into(),
            variables: vec![Variable::new("WORD", "hello")],
            steps: vec![
                say("Say next to continue"),
                ServiceCall::new("listener"),
                say("Well done. The word is $WORD"),
                say("I repeat: ${WORD}"),
            ],
        }]
    }

    /// Blocks: a loop that stops when `$I >= $ROUNDS` (a `condition` in "Arrêter quand"), then a nested
    /// loop with a fixed iteration count.
    pub fn loop_demo() -> Vec<Activity> {
        vec![Activity {
            id: "demo-loop".into(),
            name: "Démo : boucles et conditions".into(),
            description: "Une boucle jusqu'à une condition, puis des boucles imbriquées (2 × 2).".into(),
            variables: vec![Variable::new("ROUNDS", "3")],
            steps: vec![
                ServiceCall::new("loop")
                    .with_param("indexVariable", "I")
                    .storing("DONE")
                    .with_slot(
                        "body",
                        vec![
                            say("Round $I"),
                            ServiceCall::new("wait").with_param("seconds", "0.5"),
                        ],
                    )
                    .with_slot(
                        "stopWhen",
                        vec![ServiceCall::new("condition").with_param("expression", "$I >= $ROUNDS")],
                    ),
                say("Finished after $DONE rounds"),
                ServiceCall::new("loop")
                    .with_param("times", "2")
                    .with_param("indexVariable", "I")
                    .with_slot(
                        "body",
                        vec![ServiceCall::new("loop")
                            .with_param("times", "2")
                            .with_param("indexVariable", "J")
                            .with_slot("body", vec![say("Outer $I, inner $J")])],
                    ),
            ],
        }]
    }

    /// `set` and `match`: a five-round loop accumulates a total (`set`) and classifies each round
    /// (`match`): `==`, then `in`, then an "even" case that *carries on* (break = false), and finally
    /// "Sinon" when nothing matched.
    pub fn match_demo() -> Vec<Activity> {
        vec![Activity {
            id: "demo-match".into(),
            name: "Démo : set et match".into(),
            description: "Un total cumulé avec Set, et un Match qui classe chaque tour (if / else if / else).".into(),
            variables: vec![Variable::new("TOTAL", "0")],
            steps: vec![
                ServiceCall::new("loop")
                    .with_param("times", "5")
                    .with_param("indexVariable", "I")
                    .with_slot(
                        "body",
                        vec![
                            ServiceCall::new("set")
                                .with_param("variable", "TOTAL")
                                .with_param("expression", "$TOTAL + $I"),
                            ServiceCall::new("match")
                                .with_param("subject", "$I")
                                .with_slot(
                                    "cases",
                                    vec![
                                        case("==", "1", "First", true),
                                        case("in", "2, 3", "Two or three", true),
                                        case("expression", "$MATCH % 2 == 0", "Even number", false),
                                    ],
                                )
                                .with_slot("default", vec![say("Something else: $MATCH")]),
                        ],
                    ),
                say("Total is $TOTAL"),
            ],
        }]
    }
}

fn say(text: &str) -> ServiceCall {
    ServiceCall::new("speaker").with_param("text", text)
}

fn case(operator: &str, operands: &str, text: &str, break_after: bool) -> ServiceCall {
    ServiceCall::new("case")
        .with_param("operator", operator)
        .with_param("operands", operands)
        .with_param("breakAfter", break_after.to_string())
        .with_slot("body", vec![say(text)])
}

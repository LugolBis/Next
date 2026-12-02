package com.next.app.core.model

/** Activity de démonstration proposée au premier lancement (avant toute sauvegarde). */
object SampleActivities {
    fun demo(): List<Activity> = listOf(
        Activity(
            id = "demo-activity",
            name = "Démo : dis « next »",
            description = "Le speaker parle, le listener attend « next », puis le speaker répète la variable WORD.",
            variables = listOf(Variable("WORD", "hello")),
            steps = listOf(
                ServiceCall(serviceId = "speaker", params = mapOf("text" to "Say next to continue")),
                ServiceCall(serviceId = "listener"),
                ServiceCall(serviceId = "speaker", params = mapOf("text" to "Well done. The word is \$WORD")),
                ServiceCall(serviceId = "speaker", params = mapOf("text" to "I repeat: \${WORD}")),
            ),
        ),
    )

    /**
     * Démonstration des blocs : une boucle qui s'arrête quand `$I >= $ROUNDS` (service Condition dans « Arrêter quand »),
     * puis une boucle imbriquée à nombre fixe d'itérations.
     */
    fun loopDemo(): List<Activity> = listOf(
        Activity(
            id = "demo-loop",
            name = "Démo : boucles et conditions",
            description = "Une boucle jusqu'à une condition, puis des boucles imbriquées (2 × 2).",
            variables = listOf(Variable("ROUNDS", "3")),
            steps = listOf(
                ServiceCall(
                    serviceId = "loop",
                    params = mapOf("indexVariable" to "I"),
                    outputVariable = "DONE",
                    slots = mapOf(
                        "body" to listOf(
                            ServiceCall(serviceId = "speaker", params = mapOf("text" to "Round \$I")),
                            ServiceCall(serviceId = "wait", params = mapOf("seconds" to "0.5")),
                        ),
                        "stopWhen" to listOf(
                            ServiceCall(serviceId = "condition", params = mapOf("expression" to "\$I >= \$ROUNDS")),
                        ),
                    ),
                ),
                ServiceCall(serviceId = "speaker", params = mapOf("text" to "Finished after \$DONE rounds")),
                ServiceCall(
                    serviceId = "loop",
                    params = mapOf("times" to "2", "indexVariable" to "I"),
                    slots = mapOf(
                        "body" to listOf(
                            ServiceCall(
                                serviceId = "loop",
                                params = mapOf("times" to "2", "indexVariable" to "J"),
                                slots = mapOf(
                                    "body" to listOf(
                                        ServiceCall(serviceId = "speaker", params = mapOf("text" to "Outer \$I, inner \$J")),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )

    /**
     * Démonstration de `set` et `match` : une boucle de 5 tours cumule un total (`set`) et classe chaque tour (`match`) :
     * `==`, `in`, puis un case « pair » qui **continue** (break = false), enfin « Sinon » quand rien ne correspond.
     */
    fun matchDemo(): List<Activity> {
        fun say(text: String) = ServiceCall(serviceId = "speaker", params = mapOf("text" to text))
        fun case(operator: String, operands: String, text: String, breakAfter: Boolean = true) = ServiceCall(
            serviceId = "case",
            params = mapOf("operator" to operator, "operands" to operands, "breakAfter" to breakAfter.toString()),
            slots = mapOf("body" to listOf(say(text))),
        )
        return listOf(
            Activity(
                id = "demo-match",
                name = "Démo : set et match",
                description = "Un total cumulé avec Set, et un Match qui classe chaque tour (if / else if / else).",
                variables = listOf(Variable("TOTAL", "0")),
                steps = listOf(
                    ServiceCall(
                        serviceId = "loop",
                        params = mapOf("times" to "5", "indexVariable" to "I"),
                        slots = mapOf(
                            "body" to listOf(
                                ServiceCall(serviceId = "set", params = mapOf("variable" to "TOTAL", "expression" to "\$TOTAL + \$I")),
                                ServiceCall(
                                    serviceId = "match",
                                    params = mapOf("subject" to "\$I"),
                                    slots = mapOf(
                                        "cases" to listOf(
                                            case("==", "1", "First"),
                                            case("in", "2, 3", "Two or three"),
                                            case("expression", "\$MATCH % 2 == 0", "Even number", breakAfter = false),
                                        ),
                                        "default" to listOf(say("Something else: \$MATCH")),
                                    ),
                                ),
                            ),
                        ),
                    ),
                    say("Total is \$TOTAL"),
                ),
            ),
        )
    }
}

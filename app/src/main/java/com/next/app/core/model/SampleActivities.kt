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
}

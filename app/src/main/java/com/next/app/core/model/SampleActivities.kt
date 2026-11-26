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
}

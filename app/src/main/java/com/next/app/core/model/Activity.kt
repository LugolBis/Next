package com.next.app.core.model

import kotlinx.serialization.Serializable
import java.util.UUID

fun newId(): String = UUID.randomUUID().toString()

/**
 * Une « activity » : une séquence ordonnée d'appels de services + des variables globales.
 * C'est exactement ce qui est persisté dans `activities.json`.
 */
@Serializable
data class Activity(
    val id: String = newId(),
    val name: String,
    val description: String = "",
    /** Variables globales (liste ordonnée pour l'éditeur ; les noms doivent être uniques). */
    val variables: List<Variable> = emptyList(),
    val steps: List<ServiceCall> = emptyList(),
)

/** Variable globale : `WORD = "hello"`, utilisable via `$WORD` ou `${WORD}` dans les paramètres. */
@Serializable
data class Variable(val name: String, val value: String = "")

/** Un appel de service dans la séquence. */
@Serializable
data class ServiceCall(
    val id: String = newId(),
    val serviceId: String,
    /** Valeurs *brutes* (avant résolution) des paramètres, indexées par nom. */
    val params: Map<String, String> = emptyMap(),
    /** Si renseigné, la sortie du service est stockée dans cette variable (visible des étapes suivantes). */
    val outputVariable: String? = null,
    /**
     * Étapes imbriquées d'un service « bloc », par nom d'emplacement (ex. `loop` : `body`, `stopWhen`).
     * Vide pour un service ordinaire. Les anciens fichiers JSON (sans ce champ) restent lisibles.
     */
    val slots: Map<String, List<ServiceCall>> = emptyMap(),
)

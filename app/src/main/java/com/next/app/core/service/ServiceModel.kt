package com.next.app.core.service

/** Types de paramètres supportés (valeurs stockées en texte dans le JSON, validées à l'exécution). */
enum class ParamType(val label: String) {
    STRING("texte"),
    INT("entier"),
    DECIMAL("décimal"),
    BOOLEAN("booléen");

    /** Vrai si [value] (après résolution des variables) est convertible dans ce type. */
    fun accepts(value: String): Boolean = when (this) {
        STRING -> true
        INT -> value.trim().toIntOrNull() != null
        DECIMAL -> value.trim().toDoubleOrNull() != null
        BOOLEAN -> value.trim().equals("true", ignoreCase = true) || value.trim().equals("false", ignoreCase = true)
    }
}

/** Description d'un paramètre d'entrée nommé : c'est le « schéma » affiché dans l'éditeur. */
data class ParamSpec(
    val name: String,
    val type: ParamType = ParamType.STRING,
    val required: Boolean = true,
    val defaultValue: String? = null,
    val description: String = "",
)

/**
 * Contexte d'exécution transmis à un service. Volontairement sans `android.content.Context` :
 * les services Android reçoivent leur Context par injection (constructeur), ce qui garde le
 * cœur de l'app testable sans émulateur.
 *
 * @property variables copie *en lecture seule* des variables au moment de l'appel.
 */
class ExecutionContext(
    val activityName: String,
    val variables: Map<String, String>,
)

/**
 * Paramètres **déjà résolus** (variables substituées, valeurs par défaut appliquées, types validés
 * par l'engine). Les accesseurs typés lèvent [InvalidParameterException] en cas de problème.
 */
class ServiceParams(private val values: Map<String, String>) {
    fun string(name: String): String =
        values[name] ?: throw InvalidParameterException(name, "valeur manquante")

    fun int(name: String): Int =
        string(name).trim().toIntOrNull() ?: throw InvalidParameterException(name, "entier attendu")

    fun double(name: String): Double =
        string(name).trim().toDoubleOrNull() ?: throw InvalidParameterException(name, "nombre attendu")

    fun boolean(name: String): Boolean = when (string(name).trim().lowercase()) {
        "true" -> true
        "false" -> false
        else -> throw InvalidParameterException(name, "« true » ou « false » attendu")
    }
}

/** Résultat d'un appel de service. */
sealed interface ServiceResult {
    /** [output] est optionnel ; s'il est non nul et que l'étape déclare `outputVariable`, il est stocké. */
    data class Success(val output: String? = null) : ServiceResult
    data class Failure(val error: NextException) : ServiceResult
}

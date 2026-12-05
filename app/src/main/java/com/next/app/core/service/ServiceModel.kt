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
    /**
     * Vrai si le paramètre contient une liste de **noms** de variables (ex. `["$T0", "$T_DETECT"]`) et
     * non des valeurs : l'engine ne substitue alors rien (le service lit lui-même les variables dans
     * [ExecutionContext.variables]) et le validateur vérifie que chaque nom est défini.
     */
    val variableList: Boolean = false,
    /**
     * Vrai si le paramètre est une **expression** (ex. `$I >= 5 && time($T1) - time($T0) < 3000`) : jamais
     * substituée textuellement (une valeur contenant des guillemets ou des opérateurs fausserait l'analyse,
     * voire permettrait d'injecter du code) ; le service lie lui-même les `$NOM` aux variables du contexte.
     * Le validateur analyse la syntaxe et vérifie que les variables citées existent.
     */
    val expression: Boolean = false,
    /**
     * Vrai si le paramètre est une **liste d'expressions séparées par des virgules** (ex. `1, 10` ou `"a", "b"`) :
     * mêmes règles que [expression] (jamais substituée, variables liées par le service), mais la virgule sépare les
     * valeurs au lieu d'être une erreur. Le service lit la liste avec `ExpressionParser.parseList`.
     */
    val expressionList: Boolean = false,
    /**
     * Valeurs autorisées (non vide = liste déroulante dans l'éditeur). Contrôlé à l'exécution et, tant que la valeur
     * ne contient pas de `$variable`, par la validation statique.
     */
    val choices: List<String> = emptyList(),
) {
    /** Vrai si l'engine transmet la valeur **telle quelle** (sans substitution `$VAR`) : le service la lit lui-même. */
    val verbatim: Boolean get() = variableList || expression || expressionList
}

/**
 * Emplacement nommé où un service « bloc » (ex. `loop`) accueille des étapes imbriquées.
 * @property label libellé affiché dans l'éditeur au-dessus des étapes de cet emplacement.
 * @property accepts identifiants des seuls services admis ici (ex. `match` n'admet que `case` dans « Cases ») ;
 *   `null` = tout service [NextService.standalone].
 */
data class SlotSpec(
    val name: String,
    val label: String,
    val description: String = "",
    val accepts: Set<String>? = null,
)

/** Issue d'un téléchargement de ressource ([DownloadableResource.download]). */
enum class DownloadOutcome {
    /** La ressource est installée et utilisable. */
    COMPLETED,
    /** Le système a planifié le téléchargement (ex. attente du Wi-Fi) : il se poursuit sans l'application. */
    SCHEDULED,
}

/**
 * Ressource téléchargeable dont une étape a besoin et qui **manque** sur l'appareil (ex. le pack de langue de
 * reconnaissance vocale du `listener`). Renvoyée par [NextService.optionalDownloads] ; l'éditeur la propose à
 * l'utilisateur dans une pop-up, puis appelle [download].
 *
 * @property key identifiant stable de la ressource : deux étapes qui réclament la même ressource renvoient la même
 *   clé et ne sont proposées qu'une fois (ex. `listener:language:fr-FR`).
 * @property title libellé affiché dans la pop-up.
 * @property description précision facultative (usage, taille…).
 * @property download lance le téléchargement et **suspend jusqu'à son issue**. [download] reçoit un rappel de
 *   progression (0..100) à appeler autant que possible ; la fonction doit être annulable (l'annulation interrompt
 *   le téléchargement et libère les ressources système) et lancer une [NextException] en cas d'échec, dont le
 *   message est affiché à l'utilisateur.
 */
class DownloadableResource(
    val key: String,
    val title: String,
    val description: String = "",
    val download: suspend (onProgress: (Int) -> Unit) -> DownloadOutcome,
)

/**
 * Problème rencontré par un service en contrôlant les ressources d'une étape ([NextService.optionalDownloads]).
 * L'éditeur l'affiche **en rouge** dans la pop-up d'enregistrement ; il n'empêche jamais d'enregistrer.
 *
 * @property kind nature du problème : décide de ce que l'utilisateur peut faire (voir [Kind] et [retryable]).
 * @property message texte affiché à l'utilisateur : ce qui s'est passé et, si possible, comment y remédier.
 * @property code identifiant technique **stable** (ex. `listener.check_timeout`), pour différencier deux erreurs de
 *   même [kind] sans analyser le message ; affiché sous le message.
 * @property param nom du paramètre de l'étape à corriger, pour [Kind.INVALID_PARAMETER].
 * @property cause exception d'origine, conservée pour le diagnostic (non affichée).
 */
class DownloadCheckError(
    val kind: Kind,
    val message: String,
    val code: String? = null,
    val param: String? = null,
    val cause: Throwable? = null,
) {
    enum class Kind {
        /** Un paramètre de l'étape est invalide : à corriger dans l'éditeur (« Corriger »). */
        INVALID_PARAMETER,
        /** Fonction ou service système absent, trop ancien ou non autorisé sur cet appareil : réessayer n'y changera rien. */
        UNAVAILABLE,
        /** Le contrôle a échoué ou expiré, sans doute temporairement : « Réessayer » relance le contrôle. */
        CHECK_FAILED,
        /** Exception imprévue levée par le service : « Réessayer » relance le contrôle. */
        UNEXPECTED,
    }

    /** Vrai si relancer le contrôle peut suffire à faire disparaître l'erreur. */
    val retryable: Boolean get() = kind == Kind.CHECK_FAILED || kind == Kind.UNEXPECTED

    companion object {
        /**
         * Erreur correspondant à une exception levée pendant un contrôle. Utilisée par l'éditeur pour toute exception
         * qui s'échappe de [NextService.optionalDownloads], et réutilisable par les services.
         */
        fun from(e: Throwable): DownloadCheckError = when (e) {
            is InvalidParameterException ->
                DownloadCheckError(Kind.INVALID_PARAMETER, e.message.orEmpty(), param = e.param, cause = e)
            is ServiceUnavailableException, is PermissionDeniedException ->
                DownloadCheckError(Kind.UNAVAILABLE, e.message.orEmpty(), cause = e)
            is ServiceTimeoutException ->
                DownloadCheckError(Kind.CHECK_FAILED, e.message.orEmpty(), cause = e)
            else ->
                DownloadCheckError(
                    Kind.UNEXPECTED,
                    "Erreur inattendue pendant le contrôle : ${e.message ?: e::class.simpleName}",
                    cause = e,
                )
        }
    }
}

/**
 * Résultat de [NextService.optionalDownloads] pour une étape : les ressources à proposer **et/ou** les problèmes
 * rencontrés (les deux peuvent coexister : un service qui contrôle plusieurs ressources peut en réussir une et échouer
 * sur l'autre).
 */
class DownloadCheck(
    val resources: List<DownloadableResource> = emptyList(),
    val errors: List<DownloadCheckError> = emptyList(),
) {
    companion object {
        /** Rien à télécharger, aucun problème : le défaut de [NextService.optionalDownloads]. */
        val NONE = DownloadCheck()

        fun of(vararg resources: DownloadableResource) = DownloadCheck(resources = resources.toList())

        fun failed(vararg errors: DownloadCheckError) = DownloadCheck(errors = errors.toList())
    }
}

/** Résultat d'une vérification statique propre à un service ([NextService.validate]). */
data class StepCheck(val message: String, val warning: Boolean = false)

/**
 * Accès d'un service « bloc » à ses étapes imbriquées. Fourni par l'engine dans [ExecutionContext.block].
 *
 * Portée des variables : **une seule portée par exécution**. Les variables globales et les sorties de toutes les
 * étapes (y compris celles situées dans des blocs) y sont visibles par les étapes suivantes, à l'intérieur comme
 * après le bloc. Un bloc peut en outre définir une variable *locale* (ex. l'index d'une boucle) en la sauvegardant
 * puis en la restaurant : voir [variable] et [setVariable].
 */
interface BlockRunner {
    fun hasSteps(slot: String): Boolean

    /**
     * Exécute une fois les étapes de [slot], dans l'ordre. Renvoie la **sortie de la dernière étape** (ou `null`).
     * Si une étape imbriquée échoue, son erreur est **relancée** : laissez-la se propager pour arrêter l'activity.
     */
    suspend fun runSlot(slot: String): String?

    /** Nombre d'étapes **directement** contenues dans [slot]. */
    fun stepCount(slot: String): Int

    /**
     * Exécute **une seule** étape (rang [index], à partir de 0) de [slot] et renvoie sa sortie. Pour un bloc qui pilote
     * lui-même ses enfants au lieu de les enchaîner (ex. `match` : il s'arrête au premier `case` qui dit « break »).
     * Une erreur de l'étape est relancée, comme pour [runSlot].
     */
    suspend fun runStep(slot: String, index: Int): String?

    /** Valeur *courante* d'une variable (contrairement à [ExecutionContext.variables], figé à l'appel). */
    fun variable(name: String): String?

    /** Définit une variable ; `null` la supprime. */
    fun setVariable(name: String, value: String?)

    /** Signale le début de l'itération [number] (1, 2, …) : l'écran d'exécution réinitialise les étapes imbriquées. */
    suspend fun markIteration(number: Int)

    /**
     * À appeler par un bloc qui **absorbe** les erreurs de ses étapes imbriquées (ex. `retry` qui va réessayer) : tant que
     * [handles] est vrai, une erreur imbriquée ne sera pas proposée à l'utilisateur pour être « reprise », puisque le bloc
     * s'en charge. Repasser à `false` dès que le bloc **ne réessaiera plus** (dernière tentative) : l'erreur est alors
     * définitive et peut être reprise. Défaut : le bloc n'absorbe rien (`loop`, `match`, `case`…).
     */
    fun setHandlesChildErrors(handles: Boolean) {}
}

/**
 * Contexte d'exécution transmis à un service. Volontairement sans `android.content.Context` :
 * les services Android reçoivent leur Context par injection (constructeur), ce qui garde le
 * cœur de l'app testable sans émulateur.
 *
 * @property activityId identifiant de l'activity en cours (clé de persistance pour le service BI).
 * @property variables copie *en lecture seule* des variables au moment de l'appel (globales + sorties
 *   des étapes précédentes).
 * @property runStartedAtMillis instant de démarrage du run (epoch millis UTC) : identifie le run.
 * @property block non nul uniquement pour un service qui déclare des [NextService.slots].
 */
class ExecutionContext(
    val activityId: String,
    val activityName: String,
    val variables: Map<String, String>,
    val runStartedAtMillis: Long,
    val block: BlockRunner? = null,
)

/**
 * Paramètres **déjà résolus** (variables substituées, valeurs par défaut appliquées, types validés
 * par l'engine). Les accesseurs typés lèvent [InvalidParameterException] en cas de problème.
 */
class ServiceParams(private val values: Map<String, String>) {
    fun string(name: String): String =
        values[name] ?: throw InvalidParameterException(name, "valeur manquante")

    /** Valeur d'un paramètre facultatif sans défaut (`null` s'il n'est pas renseigné). */
    fun stringOrNull(name: String): String? = values[name]

    fun intOrNull(name: String): Int? =
        values[name]?.let { it.trim().toIntOrNull() ?: throw InvalidParameterException(name, "entier attendu") }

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
    /**
     * [output] est optionnel ; s'il est non nul et que l'étape déclare `outputVariable`, il est stocké.
     *
     * [variables] : variables globales à définir (ou écraser) **uniquement si l'étape réussit** (service `set`). L'engine
     * les applique en une fois : une étape qui échoue ne modifie jamais rien. Un service qui en renvoie doit aussi les
     * déclarer à l'avance dans [NextService.definedVariables] (validation statique, suggestions de l'éditeur).
     */
    data class Success(val output: String? = null, val variables: Map<String, String> = emptyMap()) : ServiceResult
    data class Failure(val error: NextException) : ServiceResult
}

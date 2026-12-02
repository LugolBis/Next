package com.next.app.core.service

import com.next.app.core.model.ServiceCall

/**
 * Contrat d'un service Next. Pour en ajouter un :
 *  1. créer une classe qui implémente cette interface (annotée `@Singleton` + `@Inject constructor`) ;
 *  2. l'enregistrer dans `di/ServicesModule.kt` (une ligne `@Binds @IntoSet`).
 * Rien d'autre à modifier : registre, éditeur et moteur le découvrent automatiquement.
 */
interface NextService {
    /** Identifiant stable, stocké dans le JSON (`"speaker"`). Ne jamais le renommer après publication. */
    val id: String

    /** Nom affiché dans l'éditeur. */
    val displayName: String

    /** Courte description affichée dans le sélecteur de service. */
    val description: String

    /** Schéma des paramètres d'entrée nommés. */
    val parameters: List<ParamSpec> get() = emptyList()

    /** Permissions Android à obtenir *avant* l'exécution (ex. `RECORD_AUDIO`). */
    val requiredPermissions: List<String> get() = emptyList()

    /**
     * Vrai si le service doit continuer à fonctionner **écran éteint / app en arrière-plan** (ex. le
     * micro du `listener`). Toute activity qui en contient un est exécutée sous un Foreground Service
     * Android (notification persistante) : voir `run/RunController`.
     */
    val requiresForeground: Boolean get() = false

    /**
     * Emplacements d'étapes imbriquées : non vide = **service « bloc »** (ex. `loop`). L'éditeur affiche alors des
     * blocs, et `execute` reçoit un [BlockRunner] dans [ExecutionContext.block] pour exécuter ces étapes.
     */
    val slots: List<SlotSpec> get() = emptyList()

    /**
     * Vrai (défaut) si le service peut être ajouté seul, n'importe où. Faux pour un service « enfant » (ex. `case`) qui
     * n'a de sens que dans un emplacement qui l'admet explicitement ([SlotSpec.accepts]) : l'éditeur ne le propose alors
     * pas dans les listes générales de services.
     */
    val standalone: Boolean get() = true

    /** Vérifications statiques propres au service sur l'étape [call] (avant sauvegarde/exécution). */
    fun validate(call: ServiceCall): List<StepCheck> = emptyList()

    /**
     * Variables que ce bloc définit **uniquement à l'intérieur** de ses emplacements (ex. l'index d'une boucle) :
     * visibles dans les étapes imbriquées, retirées (ou restaurées) à la sortie.
     */
    fun scopedVariables(call: ServiceCall): Set<String> = emptySet()

    /**
     * Variables **globales** que l'étape [call] définit en plus de son `outputVariable` (ex. la cible du service `set`) :
     * visibles des étapes suivantes. Doit correspondre aux [ServiceResult.Success.variables] renvoyées à l'exécution.
     */
    fun definedVariables(call: ServiceCall): Set<String> = emptySet()

    /**
     * Exécute le service. Fonction `suspend` : doit être **annulable** (respecter la coopération
     * des coroutines) afin que le bouton « Arrêter » libère immédiatement micro / haut-parleur.
     *
     * Peut lancer une [NextException] ; toute autre exception sera encapsulée par l'engine.
     */
    suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult

    /** Libère les ressources lourdes (TTS, recognizer…). Appelé quand l'écran d'exécution est fermé. */
    fun release() {}
}

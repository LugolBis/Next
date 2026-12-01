package com.next.app.core.service

/**
 * Toutes les erreurs « métier » de Next. Les messages sont destinés à l'utilisateur (affichés
 * dans l'écran d'exécution) : ils expliquent ce qui s'est passé.
 *
 * Un service peut lancer n'importe laquelle de ces exceptions depuis `execute` ; toute autre
 * exception est encapsulée par l'engine dans une [ServiceFailureException].
 */
sealed class NextException(message: String, cause: Throwable? = null) : Exception(message, cause)

/** L'activity référence un service qui n'est pas enregistré. */
class ServiceNotFoundException(val serviceId: String) :
    NextException("Service introuvable : « $serviceId »")

/** Un paramètre référence `$NOM` alors que cette variable n'existe pas (encore). */
class UnresolvedVariableException(val variable: String) :
    NextException("Variable non définie : \$$variable")

/** Paramètre manquant, vide ou du mauvais type. */
class InvalidParameterException(val param: String, val detail: String) :
    NextException("Paramètre « $param » invalide : $detail")

/** Une permission Android requise par le service n'est pas accordée. */
class PermissionDeniedException(val permission: String) :
    NextException("Permission refusée : $permission")

/** Ressource système indisponible (TTS non initialisé, reconnaissance vocale absente…). */
class ServiceUnavailableException(detail: String, cause: Throwable? = null) :
    NextException(detail, cause)

/** Le service n'a pas abouti dans le délai demandé. */
class ServiceTimeoutException(detail: String) : NextException(detail)

/** Une Condition marquée `failIfFalse` est fausse. */
class ConditionNotMetException(val expression: String) :
    NextException("Condition non satisfaite : $expression")

/** Exception inattendue levée par un service. */
class ServiceFailureException(val serviceId: String, cause: Throwable) :
    NextException("Le service « $serviceId » a échoué : ${cause.message ?: cause::class.simpleName}", cause)

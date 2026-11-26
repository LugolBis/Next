package com.next.app.storage

import com.next.app.core.model.Activity
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Enveloppe du fichier `activities.json`. Le champ [version] permet de migrer le format plus tard
 * (voir `JsonActivityRepository.migrate`).
 */
@Serializable
data class ActivitiesFile(
    val version: Int = CURRENT_VERSION,
    val activities: List<Activity> = emptyList(),
) {
    companion object {
        const val CURRENT_VERSION = 1
    }
}

/** Configuration JSON partagée : lisible (indentée), tolérante aux champs inconnus. */
val NextJson: Json = Json {
    prettyPrint = true
    encodeDefaults = true
    ignoreUnknownKeys = true
}

package com.next.app.core.registry

import com.next.app.core.service.NextService
import com.next.app.core.service.ServiceNotFoundException
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Annuaire des services disponibles. Hilt injecte automatiquement **tous** les services déclarés
 * avec `@Binds @IntoSet` (multibinding) : ajouter un service ne modifie jamais cette classe.
 */
@Singleton
class ServiceRegistry @Inject constructor(
    services: Set<@JvmSuppressWildcards NextService>,
) {
    private val byId: Map<String, NextService>

    init {
        val duplicates = services.groupBy { it.id }.filterValues { it.size > 1 }.keys
        check(duplicates.isEmpty()) { "Identifiants de service dupliqués : $duplicates" }
        byId = services.associateBy { it.id }
    }

    /** Tous les services, triés par nom affiché. */
    fun all(): List<NextService> = byId.values.sortedBy { it.displayName.lowercase() }

    fun find(id: String): NextService? = byId[id]

    /** @throws ServiceNotFoundException si [id] est inconnu. */
    fun require(id: String): NextService = find(id) ?: throw ServiceNotFoundException(id)

    /** Libère les ressources de tous les services (une erreur de l'un n'empêche pas les autres). */
    fun releaseAll() = byId.values.forEach { runCatching { it.release() } }
}

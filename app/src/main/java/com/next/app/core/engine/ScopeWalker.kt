package com.next.app.core.engine

import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.NextService

/**
 * Parcours de l'activity **dans l'ordre d'exécution** en suivant les règles de portée des variables :
 *
 *  - les variables globales sont visibles partout, blocs imbriqués compris ;
 *  - la sortie nommée d'une étape (`outputVariable`) et les variables qu'elle définit elle-même
 *    (`NextService.definedVariables`, ex. la cible d'un `set`) sont visibles par toutes les étapes suivantes,
 *    **à l'intérieur comme après un bloc** ;
 *  - un bloc peut déclarer des variables *locales* (`NextService.scopedVariables`, ex. l'index d'une boucle) : visibles
 *    seulement dans ses emplacements, retirées à la sortie (si elles n'existaient pas avant) ;
 *  - les emplacements d'un bloc sont parcourus dans l'ordre déclaré : « Arrêter quand » voit donc ce que « Répéter » définit.
 *
 * Une seule implémentation sert à la validation et aux suggestions de variables de l'éditeur : elles ne peuvent pas diverger.
 */
object ScopeWalker {

    fun interface Visitor {
        /** @param visible variables visibles **juste avant** [step] ; @param service `null` si le service est inconnu. */
        fun visit(step: ServiceCall, service: NextService?, visible: Set<String>, depth: Int)
    }

    fun walk(activity: Activity, registry: ServiceRegistry, visitor: Visitor) {
        val defined = LinkedHashSet<String>()
        activity.variables.forEach { if (VariableResolver.NAME_REGEX.matches(it.name)) defined += it.name }
        walkSteps(activity.steps, defined, registry, visitor, 0)
    }

    /** Variables visibles juste avant chaque étape (par identifiant) : suggestions de l'éditeur. */
    fun visibleBefore(activity: Activity, registry: ServiceRegistry): Map<String, List<String>> {
        val result = LinkedHashMap<String, List<String>>()
        walk(activity, registry) { step, _, visible, _ -> result[step.id] = visible.toList() }
        return result
    }

    private fun walkSteps(
        steps: List<ServiceCall>,
        defined: MutableSet<String>,
        registry: ServiceRegistry,
        visitor: Visitor,
        depth: Int,
    ) {
        for (step in steps) {
            val service = registry.find(step.serviceId)
            visitor.visit(step, service, defined.toSet(), depth)

            if (service != null && service.slots.isNotEmpty()) {
                val scoped = service.scopedVariables(step).filter { VariableResolver.NAME_REGEX.matches(it) }
                val introduced = scoped.filterNot { it in defined }
                defined += scoped
                service.slots.forEach { slot -> walkSteps(step.slots[slot.name].orEmpty(), defined, registry, visitor, depth + 1) }
                defined -= introduced.toSet()
            }

            service?.definedVariables(step)?.filter { VariableResolver.NAME_REGEX.matches(it) }?.let { defined += it }
            step.outputVariable?.takeIf { VariableResolver.NAME_REGEX.matches(it) }?.let { defined += it }
        }
    }
}
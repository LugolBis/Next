package com.next.app.core.model

import com.next.app.core.service.SlotSpec

/** Ligne « aplatie » de l'arbre d'étapes, pour l'éditeur et l'écran d'exécution (une liste = un affichage de blocs). */
sealed interface TreeRow {
    /** Clé stable (animations, listes paresseuses). */
    val key: String

    /** Niveau d'imbrication : 0 = racine ; +1 par bloc traversé (sert aux rails verticaux). */
    val depth: Int
}

/**
 * Une étape. [number] est hiérarchique (`2`, `2.1`, `2.1.3`) ; [parentId]/[slot] situent l'étape (`null` = racine).
 */
data class StepRow(
    val step: ServiceCall,
    override val depth: Int,
    val number: String,
    val parentId: String?,
    val slot: String?,
    val indexInSlot: Int,
    val siblingCount: Int,
    val isBlock: Boolean,
) : TreeRow {
    override val key: String get() = step.id
}

/** En-tête d'un emplacement d'un bloc (« Répéter », « Arrêter quand »). */
data class SlotRow(val owner: ServiceCall, val spec: SlotSpec, override val depth: Int) : TreeRow {
    override val key: String get() = "${owner.id}/${spec.name}"
}

/** Bouton « ajouter une étape » en fin d'emplacement (`parentId == null` : fin de la racine). */
data class AddRow(val parentId: String?, val slot: String?, override val depth: Int) : TreeRow {
    override val key: String get() = "${parentId.orEmpty()}/${slot.orEmpty()}/add"
}

/** Destination possible d'un déplacement d'étape. */
data class MoveTarget(val parentId: String?, val slot: String?, val label: String)

/**
 * Opérations **pures** sur l'arbre d'étapes (une étape peut porter des emplacements qui contiennent d'autres étapes).
 * Toutes renvoient de nouvelles listes (immuables) ; un identifiant inconnu laisse l'arbre inchangé.
 */
object StepTree {

    /** Toutes les étapes, en profondeur d'abord, dans l'ordre d'exécution. */
    fun allSteps(steps: List<ServiceCall>): List<ServiceCall> =
        steps.flatMap { listOf(it) + it.slots.values.flatMap(::allSteps) }

    fun count(steps: List<ServiceCall>): Int = allSteps(steps).size

    fun find(steps: List<ServiceCall>, id: String): ServiceCall? = allSteps(steps).firstOrNull { it.id == id }

    /** Vrai si [root] ou l'un de ses descendants a l'identifiant [id]. */
    fun containsId(root: ServiceCall, id: String): Boolean =
        root.id == id || root.slots.values.any { list -> list.any { containsId(it, id) } }

    fun update(steps: List<ServiceCall>, id: String, transform: (ServiceCall) -> ServiceCall): List<ServiceCall> =
        steps.map { step ->
            if (step.id == id) transform(step)
            else if (step.slots.isEmpty()) step
            else step.copy(slots = step.slots.mapValues { (_, children) -> update(children, id, transform) })
        }

    fun remove(steps: List<ServiceCall>, id: String): List<ServiceCall> =
        steps.filterNot { it.id == id }.map { step ->
            if (step.slots.isEmpty()) step
            else step.copy(slots = step.slots.mapValues { (_, children) -> remove(children, id) })
        }

    /** Ajoute [step] à la fin de l'emplacement [slot] du bloc [parentId] (`parentId == null` : fin de la racine). */
    fun append(steps: List<ServiceCall>, parentId: String?, slot: String?, step: ServiceCall): List<ServiceCall> =
        if (parentId == null || slot == null) steps + step
        else update(steps, parentId) { parent ->
            parent.copy(slots = parent.slots + (slot to (parent.slots[slot].orEmpty() + step)))
        }

    /** Monte (`delta = -1`) ou descend (`+1`) une étape **parmi ses voisines** du même emplacement. */
    fun moveWithin(steps: List<ServiceCall>, id: String, delta: Int): List<ServiceCall> {
        val i = steps.indexOfFirst { it.id == id }
        if (i >= 0) {
            val target = i + delta
            if (target !in steps.indices) return steps
            return steps.toMutableList().apply { add(target, removeAt(i)) }
        }
        return steps.map { step ->
            if (step.slots.isEmpty()) step
            else step.copy(slots = step.slots.mapValues { (_, children) -> moveWithin(children, id, delta) })
        }
    }

    /** Déplace une étape (et ses descendants) à la fin d'un autre emplacement. Refuse de la placer dans elle-même. */
    fun moveTo(steps: List<ServiceCall>, id: String, parentId: String?, slot: String?): List<ServiceCall> {
        val step = find(steps, id) ?: return steps
        if (parentId != null && containsId(step, parentId)) return steps
        return append(remove(steps, id), parentId, slot, step)
    }

    /**
     * Aplatit l'arbre. [slotsOf] donne les emplacements d'un service (vide pour un service ordinaire).
     * Avec [withAddRows], un [AddRow] clôt chaque emplacement ainsi que la racine (mode éditeur).
     */
    fun flatten(
        steps: List<ServiceCall>,
        slotsOf: (serviceId: String) -> List<SlotSpec>,
        withAddRows: Boolean = false,
    ): List<TreeRow> {
        val out = mutableListOf<TreeRow>()
        fun walk(list: List<ServiceCall>, depth: Int, prefix: String, parentId: String?, slot: String?) {
            list.forEachIndexed { index, step ->
                val number = prefix + (index + 1)
                val specs = slotsOf(step.serviceId)
                out += StepRow(step, depth, number, parentId, slot, index, list.size, isBlock = specs.isNotEmpty())
                specs.forEach { spec ->
                    out += SlotRow(step, spec, depth + 1)
                    walk(step.slots[spec.name].orEmpty(), depth + 1, "$number.", step.id, spec.name)
                    if (withAddRows) out += AddRow(step.id, spec.name, depth + 1)
                }
            }
        }
        walk(steps, 0, "", null, null)
        if (withAddRows) out += AddRow(null, null, 0)
        return out
    }

    /**
     * Emplacements où l'étape [movedId] peut être déplacée (hors elle-même, ses descendants et sa position actuelle).
     * Un emplacement qui n'admet que certains services ([SlotSpec.accepts]) n'est proposé qu'à eux ; un service qui n'est
     * pas [isStandalone] (ex. `case`) n'est proposé que là où il est admis explicitement (jamais à la racine).
     */
    fun moveTargets(
        steps: List<ServiceCall>,
        movedId: String,
        slotsOf: (String) -> List<SlotSpec>,
        isStandalone: (String) -> Boolean = { true },
        nameOf: (String) -> String, // en dernier : les appels existants passent une lambda finale
    ): List<MoveTarget> {
        val moved = find(steps, movedId) ?: return emptyList()
        val rows = flatten(steps, slotsOf).filterIsInstance<StepRow>()
        val current = rows.firstOrNull { it.step.id == movedId }
        val targets = mutableListOf<MoveTarget>()
        if (isStandalone(moved.serviceId)) targets += MoveTarget(null, null, "Racine de l'activity")
        rows.filter { !containsId(moved, it.step.id) }.forEach { row ->
            slotsOf(row.step.serviceId).forEach { spec ->
                if (spec.accepts?.contains(moved.serviceId) ?: isStandalone(moved.serviceId)) {
                    targets += MoveTarget(row.step.id, spec.name, "Étape ${row.number} (${nameOf(row.step.serviceId)}) › ${spec.label}")
                }
            }
        }
        return targets.filterNot { it.parentId == current?.parentId && it.slot == current?.slot }
    }
}
package com.next.app.core.engine

import com.next.app.core.service.UnresolvedVariableException

/**
 * Substitution de variables dans un texte.
 *
 * Syntaxe :
 *  - `$NOM` ou `${NOM}` → valeur de la variable (nom : lettre ou `_`, puis lettres/chiffres/`_`) ;
 *  - `$$` → un `$` littéral (échappement) ;
 *  - un `$` suivi d'autre chose (`$5`) reste tel quel.
 *
 * La substitution n'est **pas récursive** : la valeur d'une variable est insérée telle quelle.
 */
object VariableResolver {
    val NAME_REGEX = Regex("[A-Za-z_][A-Za-z0-9_]*")

    private val TOKEN = Regex("""\$\$|\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)""")

    /** @throws UnresolvedVariableException si une variable référencée n'est pas dans [variables]. */
    fun resolve(template: String, variables: Map<String, String>): String =
        TOKEN.replace(template) { match ->
            if (match.value == "\$\$") {
                "\$"
            } else {
                val name = variableName(match)
                variables[name] ?: throw UnresolvedVariableException(name)
            }
        }

    /** Noms des variables référencées dans [template] (sert à la validation statique). */
    fun referencedVariables(template: String): Set<String> =
        TOKEN.findAll(template)
            .filter { it.value != "\$\$" }
            .map { variableName(it) }
            .toSet()

    private fun variableName(match: MatchResult): String =
        match.groupValues[1].ifEmpty { match.groupValues[2] }
}

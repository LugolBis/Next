package com.next.app.core.engine

/**
 * Lit une liste de **noms** de variables saisie par l'utilisateur. Formats acceptés (mélangeables) :
 *  - tableau JSON : `["$T0", "$T_DETECT"]` ;
 *  - liste simple : `T0, T_DETECT` ou `$T0 $T_DETECT` ou `${T0};${T_DETECT}`.
 * Le préfixe `$` et les accolades sont optionnels ; l'ordre est conservé, les doublons supprimés.
 */
object VariableNameList {
    private val NAME = Regex("""\$?\{?([A-Za-z_][A-Za-z0-9_]*)\}?""")

    fun parse(raw: String): List<String> =
        NAME.findAll(raw).map { it.groupValues[1] }.distinct().toList()
}

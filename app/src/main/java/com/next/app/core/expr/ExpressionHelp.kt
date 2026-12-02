package com.next.app.core.expr

/** Aide affichée dans l'éditeur à côté d'un paramètre de type expression (services `condition`, `set`, `match`, `case`). */
object ExpressionHelp {
    val TEXT: String = """
Une expression calcule une valeur (nombre, texte, vrai/faux, date). Une Condition ou un test de Case doit produire vrai ou faux ; un Set accepte n'importe quel type.

VARIABLES — ${'$'}NOM ou ${'$'}{NOM}. Leur type est détecté : "5" est un nombre, "true" un booléen, le reste du texte.
Dans un Match, ${'$'}MATCH contient la valeur comparée (visible dans les cases, leurs blocs et « Sinon »).

LITTÉRAUX — 12  3.5  "texte"  'texte'  true  false

COMPARAISONS — ==  !=  <  <=  >  >=   (= équivaut à ==)
LOGIQUE — &&  ||  !   (ou : and  or  not),  parenthèses ( )
CALCUL — +  -  *  /  %   (+ concatène si l'un des côtés est un texte)

CASTS — number(x)  int(x)  text(x)  bool(x)  time(x)
DATES — now()   time(x) - time(y) = durée en ms   time(x) + 5000 = date décalée de 5 s   seconds(n)  minutes(n)
TEXTE — len(s)  lower(s)  upper(s)  trim(s)  contains(s, sous)  startsWith(s, p)  endsWith(s, p)  matches(s, regex)
NOMBRES — abs(x)  round(x, décimales)  floor(x)  ceil(x)  min(a, b, …)  max(a, b, …)

EXEMPLES
  ${'$'}I >= 5
  ${'$'}NOM == "Alice" && len(${'$'}NOM) > 2
  time(${'$'}T_DETECT) - time(${'$'}T0) < 1000
  now() - time(${'$'}T0) > seconds(10)
""".trimIndent()
}

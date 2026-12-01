package com.next.app.core.expr

/** Aide affichée dans l'éditeur à côté d'un paramètre de type expression (service `condition`). */
object ExpressionHelp {
    val TEXT: String = """
Une expression produit vrai ou faux.

VARIABLES — ${'$'}NOM ou ${'$'}{NOM}. Leur type est détecté : "5" est un nombre, "true" un booléen, le reste du texte.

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

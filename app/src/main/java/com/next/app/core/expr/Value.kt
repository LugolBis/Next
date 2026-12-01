package com.next.app.core.expr

import com.next.app.core.time.Timestamps
import java.math.BigDecimal
import java.time.Instant

/**
 * Valeur typée manipulée par les expressions. Quatre types :
 * texte, nombre (décimal exact : `0.1 + 0.2 == 0.3`), booléen et date/heure.
 */
sealed interface Value {
    data class Text(val value: String) : Value
    data class Num(val value: BigDecimal) : Value
    data class Bool(val value: Boolean) : Value
    data class Time(val value: Instant) : Value

    /** Nom du type, pour les messages d'erreur. */
    val typeName: String
        get() = when (this) {
            is Text -> "texte"
            is Num -> "nombre"
            is Bool -> "booléen"
            is Time -> "date/heure"
        }

    /** Représentation texte (concaténation, `text(x)`) : `3`, `2.5`, `true`, `2026-11-28T14:03:12.345+01:00`. */
    fun display(): String = when (this) {
        is Text -> value
        is Num -> value.stripTrailingZeros().toPlainString()
        is Bool -> value.toString()
        is Time -> Timestamps.format(value)
    }

    companion object {
        /**
         * Typage **automatique** de la valeur d'une variable (toujours stockée en texte) :
         * nombre décimal → [Num] ; `true`/`false` → [Bool] ; sinon [Text].
         * Les dates restent du texte jusqu'à un `time(...)` explicite (un entier ambigu ne devient jamais une date).
         */
        fun fromVariable(raw: String): Value {
            val t = raw.trim()
            t.toBigDecimalOrNull()?.let { return Num(it) }
            if (t.equals("true", ignoreCase = true)) return Bool(true)
            if (t.equals("false", ignoreCase = true)) return Bool(false)
            return Text(raw)
        }
    }
}

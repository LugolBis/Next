package com.next.app.core.time

import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import java.time.DateTimeException
import java.time.Instant
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit

/** Format de sortie d'un timestamp. */
enum class TimestampFormat {
    /** `2026-11-28T14:03:12.345+01:00` (ISO-8601, millisecondes, décalage explicite). */
    ISO,

    /** Millisecondes depuis 1970-01-01T00:00:00Z, ex. `1795957392345`. */
    EPOCH_MILLIS,
}

/**
 * Formatage et lecture des timestamps échangés entre services (Clock, Listener, BI…).
 * Tous les instants sont tronqués à la milliseconde pour des valeurs comparables d'un format à l'autre.
 */
object Timestamps {
    /** Fuseau « heure européenne » par défaut (CET/CEST, bascule été/hiver gérée par la tzdata). */
    val PARIS: ZoneId = ZoneId.of("Europe/Paris")

    /** Taille minimale (en chiffres) pour qu'un entier soit interprété comme epoch millis (≥ 2001). */
    private const val EPOCH_MILLIS_MIN_DIGITS = 12

    private val ISO_MILLIS: DateTimeFormatter = DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSSXXX")

    /** Paramètres communs à tous les services qui produisent un timestamp (`clock`, `listener`). */
    val OUTPUT_PARAMS: List<ParamSpec> = listOf(
        ParamSpec("format", ParamType.STRING, required = false, defaultValue = "ISO",
            description = "Format du timestamp : ISO (2026-11-28T14:03:12.345+01:00) ou EPOCH_MILLIS"),
        ParamSpec("zone", ParamType.STRING, required = false, defaultValue = "Europe/Paris",
            description = "Fuseau horaire (Europe/Paris, UTC, …) ; sans effet pour EPOCH_MILLIS"),
    )

    fun format(instant: Instant, format: TimestampFormat = TimestampFormat.ISO, zone: ZoneId = PARIS): String {
        val millis = instant.truncatedTo(ChronoUnit.MILLIS)
        return when (format) {
            TimestampFormat.ISO -> OffsetDateTime.ofInstant(millis, zone).format(ISO_MILLIS)
            TimestampFormat.EPOCH_MILLIS -> millis.toEpochMilli().toString()
        }
    }

    /** Formate [instant] selon les paramètres `format` et `zone` (déjà résolus) d'un service. */
    fun format(instant: Instant, params: ServiceParams): String = format(
        instant,
        parseFormat(params.string("format")),
        parseZone(params.string("zone")),
    )

    fun parseFormat(text: String): TimestampFormat =
        TimestampFormat.entries.firstOrNull { it.name.equals(text.trim(), ignoreCase = true) }
            ?: throw InvalidParameterException("format", "« $text » inconnu (valeurs : ${TimestampFormat.entries.joinToString()})")

    fun parseZone(text: String): ZoneId = try {
        ZoneId.of(text.trim())
    } catch (e: DateTimeException) {
        throw InvalidParameterException("zone", "fuseau « $text » inconnu (ex. Europe/Paris, UTC)")
    }

    /**
     * Relit un timestamp produit par [format] : ISO-8601 (avec `Z`, un décalage ou `[Europe/Paris]`)
     * ou epoch millis (≥ 12 chiffres). Renvoie `null` si [text] n'est pas un timestamp.
     */
    fun parse(text: String): Instant? {
        val t = text.trim()
        if (t.isEmpty()) return null
        if (t.length >= EPOCH_MILLIS_MIN_DIGITS && t.all { it.isDigit() }) {
            return t.toLongOrNull()?.let { Instant.ofEpochMilli(it) }
        }
        if (!t[0].isDigit()) return null
        return try {
            OffsetDateTime.parse(t).toInstant()
        } catch (e: DateTimeException) {
            try {
                ZonedDateTime.parse(t).toInstant()
            } catch (e2: DateTimeException) {
                null
            }
        }
    }
}

package com.next.app.services

import android.Manifest
import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceUnavailableException
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.delay

@Singleton
class VibrateService @Inject constructor(
    @ApplicationContext private val context: Context,
) : NextService {

    override val id = "vibrate"
    override val displayName = "Vibrate"
    override val description = "Fait vibrer le smartphone pendant le nombre de secondes choisi."

    override val parameters = listOf(
        ParamSpec(
            name = "seconds",
            type = ParamType.DECIMAL,
            required = false,
            defaultValue = "1",
            description = "Durée en secondes (decimales authorisées, e.g. 0.5) max 60.",
        ),
    )

    override val requiredPermissions: List<String> get() = listOf(Manifest.permission.VIBRATE)

    override val requiresForeground: Boolean get() = false

    override suspend fun execute(
        context: ExecutionContext,
        params: ServiceParams,
    ): ServiceResult {
        val seconds = params.double("seconds")
        if (seconds <= 0.0) {
            throw InvalidParameterException("seconds", "doit être strictement positif")
        }

        if (seconds > 60.0) {
            throw InvalidParameterException("seconds", "ne peut pas excéder les 60 secondes pour préserver l'intégrité physique de l'appareil.")
        }

        val vibrator = resolveVibrator()
            ?: throw ServiceUnavailableException("Vibrator n'est pas disponible sur cet appareil")
        if (!vibrator.hasVibrator()) {
            throw ServiceUnavailableException("Cet appareil n'a pas de vibrator")
        }

        val durationMs = (seconds * 1_000.0).toLong()

        // API 26+ → VibrationEffect (minSdk du projet = 26, pas de branche).
        val effect = VibrationEffect.createOneShot(durationMs, VibrationEffect.DEFAULT_AMPLITUDE)
        vibrator.vibrate(effect)

        try {
            // Garde la coroutine en vie pour que l'annulation (Stop) coupe la vibration.
            delay(durationMs)
        } finally {
            // No-op si la vibration est déjà finie ; coupe net si annulé.
            vibrator.cancel()
        }

        // Sortie = timestamp de fin
        return ServiceResult.Success(output = System.currentTimeMillis().toString())
    }

    override fun release() {
        // Filet de sécurité : si un run se termine de façon inattendue, on ne laisse
        // jamais une vibration orpheline se poursuivre.
        resolveVibrator()?.cancel()
    }

    private fun resolveVibrator(): Vibrator? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val manager = context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager
            manager?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        }
}
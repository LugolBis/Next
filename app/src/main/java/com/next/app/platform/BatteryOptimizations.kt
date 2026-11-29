package com.next.app.platform

import android.content.Context
import android.content.Intent
import android.os.PowerManager
import android.provider.Settings

/**
 * Aide pour l'optimisation de batterie (Doze / App Standby). Un Foreground Service n'est pas exempté de
 * Doze : sur certains appareils (Xiaomi, Huawei, Samsung…) l'écoute peut être suspendue écran éteint
 * si l'app est « optimisée ». On guide l'utilisateur vers l'écran système où l'exclure.
 */
object BatteryOptimizations {
    fun isIgnoring(context: Context): Boolean =
        context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)

    /**
     * Ouvre la liste système des optimisations de batterie (aucune permission requise). Alternative :
     * `ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` + permission `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`
     * (boîte de dialogue directe, mais politique Play Store restrictive : à réserver à une distribution hors Play).
     */
    fun settingsIntent(): Intent = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
}

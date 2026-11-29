package com.next.app

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.next.app.ui.navigation.NextNavHost
import com.next.app.ui.theme.NextTheme
import dagger.hilt.android.AndroidEntryPoint

@AndroidEntryPoint
class MainActivity : ComponentActivity() {

    /** Activity à afficher suite à un clic sur la notification du Foreground Service. */
    private var openRunId by mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        openRunId = intent?.getStringExtra(EXTRA_OPEN_RUN_ID)
        setContent {
            NextTheme {
                NextNavHost(openRunId = openRunId, onRunOpened = { openRunId = null })
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        openRunId = intent.getStringExtra(EXTRA_OPEN_RUN_ID)
    }

    companion object {
        const val EXTRA_OPEN_RUN_ID = "open_run_id"
    }
}

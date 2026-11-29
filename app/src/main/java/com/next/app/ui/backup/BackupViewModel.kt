package com.next.app.ui.backup

import android.content.Context
import android.net.Uri
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.storage.BackupManager
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import javax.inject.Inject

/** Export/import de la sauvegarde JSON via le Storage Access Framework (l'utilisateur choisit le fichier). */
@HiltViewModel
class BackupViewModel @Inject constructor(
    @ApplicationContext private val context: Context,
    private val backup: BackupManager,
) : ViewModel() {

    private val _messages = MutableSharedFlow<String>(extraBufferCapacity = 4)
    val messages: SharedFlow<String> = _messages.asSharedFlow()

    fun exportTo(uri: Uri) {
        viewModelScope.launch {
            val message = try {
                val bytes = backup.export().toByteArray(Charsets.UTF_8)
                withContext(Dispatchers.IO) {
                    val out = context.contentResolver.openOutputStream(uri, "wt") ?: error("Impossible d'ouvrir le fichier de destination.")
                    out.use { it.write(bytes) }
                }
                "Sauvegarde exportée."
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                "Échec de l'export : ${e.message}"
            }
            _messages.emit(message)
        }
    }

    fun importFrom(uri: Uri) {
        viewModelScope.launch {
            val message = try {
                val text = withContext(Dispatchers.IO) {
                    val input = context.contentResolver.openInputStream(uri) ?: error("Impossible d'ouvrir le fichier.")
                    input.use { it.readBytes().toString(Charsets.UTF_8) }
                }
                val r = backup.import(text)
                "Sauvegarde importée : ${r.activities} activity(ies), ${r.dashboards} dashboard(s), ${r.runs} run(s)."
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                "Échec de l'import : ${e.message}"
            }
            _messages.emit(message)
        }
    }
}

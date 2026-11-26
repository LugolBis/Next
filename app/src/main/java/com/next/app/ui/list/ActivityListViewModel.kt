package com.next.app.ui.list

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.model.Activity
import com.next.app.storage.ActivityRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class ActivityListViewModel @Inject constructor(
    private val repository: ActivityRepository,
) : ViewModel() {

    /** `null` tant que le fichier JSON n'est pas chargé. */
    val activities: StateFlow<List<Activity>?> =
        repository.activities.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    fun delete(id: String) {
        viewModelScope.launch { repository.delete(id) }
    }
}

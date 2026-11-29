package com.next.app.ui.navigation

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp

/** Les deux pages de premier niveau : « Next » = activities, « Previous » = dashboards. */
enum class Section { NEXT, PREVIOUS }

/**
 * Header de l'application : « Next » (activities) à gauche, « Previous » (dashboards) à droite,
 * **même composant, même hauteur, même alignement vertical**. La page courante est surlignée
 * (pilule colorée + gras + souligné) et exposée à l'accessibilité (`Role.Tab`, état sélectionné).
 */
@Composable
fun NextHeader(
    section: Section,
    onNavigate: (Section) -> Unit,
    onExport: () -> Unit,
    onImport: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainer, modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.statusBarsPadding().height(64.dp).padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HeaderTab("Next", selected = section == Section.NEXT) { onNavigate(Section.NEXT) }
            Spacer(Modifier.weight(1f))
            HeaderTab("Previous", selected = section == Section.PREVIOUS) { onNavigate(Section.PREVIOUS) }
            OverflowMenu(onExport, onImport)
        }
    }
}

@Composable
private fun HeaderTab(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val background by animateColorAsState(if (selected) colors.primaryContainer else Color.Transparent, label = "tabBackground")
    val foreground by animateColorAsState(if (selected) colors.onPrimaryContainer else colors.onSurfaceVariant, label = "tabForeground")
    Box(
        modifier = Modifier
            .height(40.dp)
            .clip(RoundedCornerShape(20.dp))
            .background(background)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .padding(horizontal = 20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = foreground,
            style = MaterialTheme.typography.titleMedium,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            textDecoration = if (selected) TextDecoration.Underline else TextDecoration.None,
        )
    }
}

@Composable
private fun OverflowMenu(onExport: () -> Unit, onImport: () -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { expanded = true }) { Icon(Icons.Default.MoreVert, "Sauvegarde") }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            DropdownMenuItem(text = { Text("Exporter une sauvegarde") }, onClick = { expanded = false; onExport() })
            DropdownMenuItem(text = { Text("Importer une sauvegarde") }, onClick = { expanded = false; onImport() })
        }
    }
}

package com.next.app.core.permission

/** Abstraction du test de permission (implémentation Android dans `platform/`, faux dans les tests). */
fun interface PermissionChecker {
    fun isGranted(permission: String): Boolean
}

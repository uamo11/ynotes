package app.uamo.ynotes.utils

import android.content.Context
import android.os.Build
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_WEAK
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL

/**
 * Picks authenticators the device really supports. Asking for BIOMETRIC_STRONG | DEVICE_CREDENTIAL
 * fails on Android 9-10, and BIOMETRIC_STRONG alone rejects the many fingerprint sensors rated
 * "weak": in both cases the fingerprint was never asked for.
 */
object BiometricAuth {
    private fun ok(context: Context, authenticators: Int) =
        BiometricManager.from(context).canAuthenticate(authenticators) == BiometricManager.BIOMETRIC_SUCCESS

    /** Fingerprint (or other biometric) only, strongest available; null if none is enrolled. */
    fun biometricOnly(context: Context): Int? = when {
        ok(context, BIOMETRIC_STRONG) -> BIOMETRIC_STRONG
        ok(context, BIOMETRIC_WEAK) -> BIOMETRIC_WEAK
        else -> null
    }

    /** Biometric with the screen lock (PIN/pattern) as alternative; null if neither works. */
    fun biometricOrCredential(context: Context): Int? {
        val candidates = if (Build.VERSION.SDK_INT >= 30) {
            listOf(BIOMETRIC_STRONG or DEVICE_CREDENTIAL, BIOMETRIC_WEAK or DEVICE_CREDENTIAL)
        } else {
            listOf(BIOMETRIC_WEAK or DEVICE_CREDENTIAL)
        }
        return candidates.firstOrNull { ok(context, it) }
    }

    /** Whether the fingerprint option can be offered at all. */
    fun isAvailable(context: Context) = biometricOnly(context) != null || biometricOrCredential(context) != null

    /** DEVICE_CREDENTIAL prompts must not have a negative button; biometric-only ones need one. */
    fun allowsCredential(authenticators: Int) = authenticators and DEVICE_CREDENTIAL != 0
}

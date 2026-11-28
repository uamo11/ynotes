# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.

-keep class app.uamo.ynotes.widget.** { *; }
-keep class androidx.glance.appwidget.** { *; }
-keep class app.uamo.ynotes.data.** { *; }
-keep class app.uamo.ynotes.utils.AppCacheManager$CachedApp { *; }

# Rust core: JNI looks up these classes and native methods by name.
-keepclasseswithmembernames class app.uamo.ynotes.core.** { native <methods>; }

# Backups: keep the manifest's field names stable across versions (Gson reads them by name).
-keep class app.uamo.ynotes.utils.BackupManager$BackupManifest { *; }
# Gson TypeToken needs the generic signature, which R8 full mode strips otherwise.
-keepattributes Signature
-keep class * extends com.google.gson.reflect.TypeToken

# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.

-keep class app.uamo.ynotes.widget.** { *; }
-keep class androidx.glance.appwidget.** { *; }
-keep class app.uamo.ynotes.data.** { *; }
-keep class app.uamo.ynotes.utils.AppCacheManager$CachedApp { *; }

# Rust core: JNI looks up these classes and native methods by name.
-keepclasseswithmembernames class app.uamo.ynotes.core.** { native <methods>; }

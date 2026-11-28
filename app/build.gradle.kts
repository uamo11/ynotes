import java.util.Base64

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("com.google.devtools.ksp")
}

android {
    namespace = "app.uamo.ynotes"
    compileSdk = 34

    defaultConfig {
        applicationId = "uamo11.ynotes"
        minSdk = 24
        targetSdk = 34
        versionCode = 26
        versionName = "1.1.4"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // Release signing key: only in the repository's GitHub secrets (YNOTES_KEYSTORE_*), never in
    // the repo. Without it (local builds, pull requests) release APKs use the debug key.
    val releaseKeystoreBase64 = System.getenv("YNOTES_KEYSTORE_BASE64")
    val hasReleaseKey = !releaseKeystoreBase64.isNullOrBlank()

    signingConfigs {
        if (hasReleaseKey) {
            create("release") {
                val keystoreFile = layout.buildDirectory.file("signing/release.p12").get().asFile
                keystoreFile.parentFile.mkdirs()
                keystoreFile.writeBytes(
                    Base64.getDecoder().decode(releaseKeystoreBase64!!.replace("\\s".toRegex(), ""))
                )
                val password = System.getenv("YNOTES_KEYSTORE_PASSWORD")
                storeFile = keystoreFile
                storeType = "PKCS12"
                storePassword = password
                keyAlias = System.getenv("YNOTES_KEY_ALIAS") ?: "ynotes"
                keyPassword = password
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            signingConfig = signingConfigs.getByName(if (hasReleaseKey) "release" else "debug")
        }
    }
    // "probe": the release build (R8, not debuggable) signed with the debug key, so the memory
    // probe measures what users run. Debug Compose builds are several times slower to draw.
    buildTypes.create("probe") {
        initWith(buildTypes.getByName("release"))
        signingConfig = signingConfigs.getByName("debug")
        matchingFallbacks += listOf("release")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
    }
    composeOptions {
        kotlinCompilerExtensionVersion = "1.5.11"
    }
}

// ── Rust core (core/) ────────────────────────────────────────────────
// Builds libynotes_core.so for each ABI with cargo-ndk into src/main/jniLibs before every build.
// Needs Rust, the Android targets and cargo-ndk (see README). Pass -Pynotes.skipRust=true to
// build without it: the app then falls back to its plain Kotlin search.
val rustAbis = listOf("arm64-v8a", "armeabi-v7a", "x86_64")
val skipRust = (findProperty("ynotes.skipRust") as String?)?.toBoolean() == true
val jniLibsDir = file("src/main/jniLibs")

val cargoBuild by tasks.registering(Exec::class) {
    group = "rust"
    description = "Builds the Rust core for Android with cargo-ndk"
    onlyIf { !skipRust }
    workingDir = rootProject.file("core")
    commandLine(
        buildList {
            addAll(listOf("cargo", "ndk"))
            rustAbis.forEach { addAll(listOf("-t", it)) }
            addAll(listOf("-P", "24", "-o", jniLibsDir.absolutePath, "build", "--release"))
        }
    )
    inputs.dir(rootProject.file("core/src"))
    inputs.file(rootProject.file("core/Cargo.toml"))
    inputs.file(rootProject.file("core/Cargo.lock"))
    outputs.dir(jniLibsDir)
}

tasks.matching { it.name == "preBuild" }.configureEach { dependsOn(cargoBuild) }

dependencies {
    implementation("androidx.core:core-ktx:1.12.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.6.2")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.6.2")
    implementation("androidx.activity:activity-compose:1.8.0")
    implementation(platform("androidx.compose:compose-bom:2024.09.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.biometric:biometric:1.1.0")
    implementation("com.google.code.gson:gson:2.10.1")
    implementation("androidx.compose.material:material-icons-extended")
    
    // Glance AppWidget
    implementation("androidx.glance:glance-appwidget:1.1.0")
    implementation("androidx.glance:glance-material3:1.1.0")
    
    // Navigation & ViewModel
    implementation("androidx.navigation:navigation-compose:2.7.5")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.6.2")
    implementation("androidx.lifecycle:lifecycle-process:2.6.2")
    
    // Safe Zone gallery: video playback with hardware decoders (1.4.x: compileSdk 34)
    implementation("androidx.media3:media3-exoplayer:1.4.1")
    implementation("androidx.media3:media3-ui:1.4.1")

    // Room
    val room_version = "2.6.0"
    implementation("androidx.room:room-runtime:$room_version")
    implementation("androidx.room:room-ktx:$room_version")
    ksp("androidx.room:room-compiler:$room_version")

    // Testing
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.8.0")
    // org.json is part of Android but only stubs in JVM unit tests
    testImplementation("org.json:json:20240303")
    androidTestImplementation("androidx.test:runner:1.5.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.5")
}

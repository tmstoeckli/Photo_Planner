plugins {
    id("com.android.application")
}

android {
    namespace = "ch.photoplanner.mobile"
    compileSdk = 36

    defaultConfig {
        applicationId = "ch.photoplanner.mobile"
        // Geräte-Mindestanforderung (ADR-0043): Android 8.0 (API 26), wie die NDK-Zielversion der Rust-Bibliothek.
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // Die Rust-Bibliothek wird für Telefone (arm64) und den Emulator (x86_64) gebaut.
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

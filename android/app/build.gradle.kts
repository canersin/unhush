plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Surum tek yerde: ustteki Cargo.toml
val unhushVersion = Regex("(?m)^version = \"(.+)\"").find(rootDir.resolve("../Cargo.toml").readText())!!.groupValues[1]

android {
    namespace = "app.unhush"
    compileSdk = 37
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "app.unhush"
        minSdk = 26
        targetSdk = 36
        versionName = unhushVersion
        versionCode = unhushVersion.split(".").fold(0) { n, part -> n * 100 + part.toInt() }
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    // Imza anahtari depoda durmaz; verilmezse imzasiz surum cikar
    val store = System.getenv("UNHUSH_KEYSTORE")
    if (store != null) {
        signingConfigs.create("release") {
            storeFile = file(store)
            storePassword = System.getenv("UNHUSH_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("UNHUSH_KEY_ALIAS")
            keyPassword = System.getenv("UNHUSH_KEYSTORE_PASSWORD")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (store != null) signingConfig = signingConfigs["release"]
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    packaging.jniLibs {
        useLegacyPackaging = true // motorlar calistirilabilir dosya olarak acilmali
        keepDebugSymbols += "**/*.so" // zaten soyulmus; lua dosyalari ELF degil
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.13.1")
}

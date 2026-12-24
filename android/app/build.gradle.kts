plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Surum tek yerde: ustteki Cargo.toml
val cargo = rootDir.resolve("../Cargo.toml").readText()
val unhushVersion = Regex("(?m)^version = \"(.+)\"").find(cargo)!!.groupValues[1]
val unhushCode = Regex("(?m)^android-version-code = (\\d+)").find(cargo)!!.groupValues[1].toInt()
check(unhushCode == unhushVersion.split(".").fold(0) { n, part -> n * 100 + part.toInt() }) { "Cargo.toml: android-version-code does not match $unhushVersion" }

android {
    namespace = "app.unhush"
    compileSdk = 37
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "app.unhush"
        minSdk = 26
        targetSdk = 36
        versionName = unhushVersion
        versionCode = unhushCode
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
    // github: yeni sürümü kendisi arar ve indirir. fdroid: güncellemeyi F-Droid yapar; unhush.app alan adı
    // bizim olmadığı için F-Droid'de kimlik depo adresinden gelir. İki kimlik de yayından sonra değişmez
    flavorDimensions += "store"
    productFlavors {
        create("github") { buildConfigField("boolean", "UPDATES", "true") }
        create("fdroid") {
            applicationId = "io.github.canersin.unhush"
            buildConfigField("boolean", "UPDATES", "false")
        }
    }
    // Google'ın anahtarıyla şifrelenmiş bağımlılık listesi: F-Droid kabul etmez
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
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
    buildFeatures {
        compose = true
        buildConfig = true
    }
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

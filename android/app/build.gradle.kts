plugins {
    id("com.android.application")
}

android {
    namespace = "com.pcremote.app"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.pcremote.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 17
        versionName = "1.8.5"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            // Signed with the local debug key so the release APK is directly installable.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    // Pure-Java QR decoder used by the local-connect QR scanner (Camera2 preview
    // and frame capture are framework APIs, so no AndroidX dependency is needed).
    implementation("com.google.zxing:core:3.5.3")

    // JVM-only test dependencies (not packaged into the APK).
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}

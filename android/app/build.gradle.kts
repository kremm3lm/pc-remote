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
        versionCode = 13
        versionName = "1.8.1"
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

    // JVM-only test dependencies (not packaged into the APK).
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}

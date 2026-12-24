plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}
apply(from = rootProject.file("gradle/release-signing.gradle"))
android {
    namespace = "fi.sorola.sorocrypt"
    compileSdk = 35
    ndkVersion = "27.0.12077973"
    defaultConfig {
        applicationId = "fi.sorola.sorocrypt"
        minSdk = 26
        targetSdk = 35
        versionCode = 4
        versionName = "0.3.1-alpha"
        ndk {
            abiFilters += "arm64-v8a"
            if (System.getenv("SOROCRYPT_EXTRA_ABIS") == "1") {
                abiFilters += listOf("armeabi-v7a", "x86_64")
            }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { compose = true }
    sourceSets.getByName("main").assets.srcDir(rootProject.file("../../locales"))
}
dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.documentfile:documentfile:1.0.1")
    implementation("net.java.dev.jna:jna:5.17.0@aar")
}

// Resolve actual AAR/JAR files, beyond the dependency report, for an offline build.
tasks.register("prefetchAndroid") {
    doLast {
        listOf("debugCompileClasspath","debugRuntimeClasspath","releaseCompileClasspath",
            "releaseRuntimeClasspath","kotlinCompilerClasspath","kotlinCompilerPluginClasspathDebug",
            "kotlinCompilerPluginClasspathRelease","androidApis","androidJdkImage").forEach { name ->
            configurations.findByName(name)?.takeIf { it.isCanBeResolved }?.resolve()
        }
    }
}

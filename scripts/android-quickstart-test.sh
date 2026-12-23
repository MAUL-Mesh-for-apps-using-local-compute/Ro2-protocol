#!/usr/bin/env bash
# Follows android/README.md from a new, empty Android project and builds it.
# Run scripts/build-android.sh first.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
app=$(mktemp -d)
trap 'rm -rf "$app"' EXIT
mkdir -p "$app/app/src/main/kotlin"

cat >"$app/settings.gradle.kts" <<KTS
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
include(":app")
include(":maul")
project(":maul").projectDir = file("$root/android/sdk/maul")
KTS
cat >"$app/build.gradle.kts" <<'KTS'
plugins {
    id("com.android.application") version "9.5.3" apply false
    id("com.android.library") version "9.5.3" apply false
}
KTS
echo "android.useAndroidX=true" >"$app/gradle.properties"
cat >"$app/app/build.gradle.kts" <<'KTS'
plugins { id("com.android.application") }
android {
    namespace = "com.example.quickstart"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
dependencies { implementation(project(":maul")) }
KTS
echo '<manifest />' >"$app/app/src/main/AndroidManifest.xml"
cat >"$app/app/src/main/kotlin/QuickStart.kt" <<'KT'
import android.content.Context
import dev.maul.Maul
import dev.maul.Message

suspend fun quickStart(context: Context, linkFromTheHubsQrCode: String) {
    val maul = Maul.connect(context)
    maul.pair(linkFromTheHubsQrCode)
    maul.auto().generate(listOf(Message(Message.Role.USER, "Hello")))
        .collect { print(it.content.orEmpty()) }
}
KT
gradle --no-daemon -p "$app" :app:assembleDebug

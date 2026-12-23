plugins {
    id("com.android.application")
}

android {
    namespace = "dev.maul.sample"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.maul.sample"
        minSdk = 26
        targetSdk = 36
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(project(":maul"))
}

// Run `scripts/build-android.sh` first: it puts the native libraries and the
// generated bindings into src/main.
plugins {
    id("com.android.library")
}

android {
    namespace = "dev.maul"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.12.0@aar")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    // Unit tests run on the build machine, so they need JNA's desktop jar.
    // TestNG, because JUnit's licence is not on this project's list.
    testImplementation("net.java.dev.jna:jna:5.12.0")
    testImplementation("org.testng:testng:7.11.0")
    testImplementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
}

tasks.withType<Test>().configureEach {
    useTestNG()
    // The host build of maul-ffi, and the link to a real hub, if any.
    systemProperty("jna.library.path", rootDir.resolve("../../target/debug").absolutePath)
    System.getenv("MAUL_TEST_LINK")?.let { systemProperty("maul.test.link", it) }
    testLogging { events("passed", "skipped", "failed") }
}

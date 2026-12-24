# maul (Kotlin, Android)

Client for Rule of Two hubs. Not on Maven Central yet, so you include it from
a clone of this repository.

## Quick start

1. Build the native libraries and bindings (needs Rust, the Android NDK and
   `cargo install cargo-ndk`):

   ```sh
   git clone https://github.com/MAUL-Mesh-for-apps-using-local-compute/Ro2-protocol.git
   Ro2-protocol/scripts/build-android.sh
   ```

2. In your app's `settings.gradle.kts`:

   ```kotlin
   include(":maul")
   project(":maul").projectDir = file("../Ro2-protocol/android/sdk/maul")
   ```

3. In your app module (`minSdk` 26 or later), add
   `implementation(project(":maul"))`. Your root build needs the
   `com.android.library` plugin declared beside `com.android.application`.

4. Use it:

   ```kotlin
   val maul = Maul.connect(context)
   maul.pair(linkFromTheHubsQrCode)
   maul.auto().generate(listOf(Message(Message.Role.USER, "Hello")))
       .collect { print(it.content.orEmpty()) }
   ```

Errors are `MaulException` subclasses:

```kotlin
try {
    maul.pair(link)
} catch (e: MaulException.Unreachable) {
    // Is the hub running, and on this network?
}
```

`nearbyHubs(context)` is a `Flow` of the hubs announcing themselves on the
network. Listening does not pair or connect.

The app only connects to the hub in the pairing link (and its relay, if it
names one). Keys are encrypted with the Android Keystore. A working app is in
[`sdk/sample`](sdk/sample). Not yet tried on a physical phone.

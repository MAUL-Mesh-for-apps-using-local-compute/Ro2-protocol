package dev.maul

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.testng.Assert.assertEquals
import org.testng.Assert.assertTrue
import org.testng.annotations.Test
import uniffi.maul_ffi.routeScenario

class RouterVectorTest {
    @Test
    fun routerAgreesWithTheSharedVectors() {
        // Tests run in android/sdk/maul.
        val text = File("../../../spec/test-vectors/router/vectors.json").readText()
        val cases = Json.parseToJsonElement(text).jsonArray.map { it.jsonObject }
        assertTrue(cases.size >= 40)
        for (one in cases) {
            val expect = one.getValue("expect").jsonArray.map { it.jsonPrimitive.content }
            assertEquals(routeScenario(one.toString()), expect, one.getValue("name").toString())
        }
    }
}

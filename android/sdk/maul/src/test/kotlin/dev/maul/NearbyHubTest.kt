package dev.maul

import org.testng.Assert.assertEquals
import org.testng.Assert.assertNull
import org.testng.annotations.Test

class NearbyHubTest {
    @Test
    fun readsAHubFromItsTextRecord() {
        val hub = nearbyHub(mapOf("node" to "abc".toByteArray(), "name" to "Office".toByteArray()))
        assertEquals(hub, NearbyHub("abc", "Office"))
        assertNull(nearbyHub(mapOf("name" to "no node".toByteArray())))
    }
}

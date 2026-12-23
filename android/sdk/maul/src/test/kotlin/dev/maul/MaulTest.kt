package dev.maul

import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import org.testng.Assert.assertEquals
import org.testng.Assert.assertThrows
import org.testng.SkipException
import org.testng.annotations.Test
import uniffi.maul_ffi.MaulException

private class MemoryStore : StateStore {
    var state: ByteArray? = null
    override fun load() = state
    override fun save(state: ByteArray) {
        this.state = state
    }
}

private fun reply(text: String) = ReplySource { _, _ -> flowOf(Delta(content = text)) }

private fun refuse(code: String) =
    ReplySource { _, _ -> flow<Delta> { throw MaulException.Refused(code, "simulated") } }

private val hang = ReplySource { _, _ -> flow<Delta> { awaitCancellation() } }

private fun run(vararg sources: ReplySource): List<String?> = runBlocking {
    fallback(sources.toList(), 100, emptyList(), GenerateOptions()).toList().map { it.content }
}

class MaulTest {
    @Test
    fun fallsBackAfterARefusalOrSilence() {
        assertEquals(run(refuse("quota_exceeded"), reply("b")), listOf("b"))
        assertEquals(run(hang, reply("b")), listOf("b"))
    }

    @Test
    fun unauthorizedDoesNotFallBack() {
        assertThrows(MaulException.Refused::class.java) { run(refuse("unauthorized"), reply("b")) }
    }

    @Test
    fun reportsWhenEverySourceFails() {
        assertThrows(ExhaustedException::class.java) { run(refuse("timeout")) }
    }

    @Test
    fun requestBodyEscapesText() {
        val body = body(listOf(Message(Message.Role.USER, "a \"b\"\n")), GenerateOptions(8))
        assertEquals(body, """{"messages":[{"role":"user","content":"a \"b\"\u000a"}],"max_tokens":8}""")
    }

    @Test
    fun identityIsKeptBetweenRuns() {
        val store = MemoryStore()
        Maul.open(store, "Test")
        val saved = store.state!!.copyOf()
        Maul.open(store, "Test")
        assertEquals(store.state, saved)
    }

    /** `scripts/android-test.sh` runs a real hub and sets the link. */
    @Test
    fun pairsAndStreamsFromARealHub() {
        val link = System.getProperty("maul.test.link") ?: throw SkipException("no hub")
        runBlocking {
            val maul = Maul.open(MemoryStore(), "Kotlin test")
            maul.pair(link)
            assertEquals(maul.hubName, "Kotlin test hub")
            val text = maul.auto().generate(listOf(Message(Message.Role.USER, "ping")))
                .toList().joinToString("") { it.content.orEmpty() }
            assertEquals(text, "echo: ping")
        }
    }
}

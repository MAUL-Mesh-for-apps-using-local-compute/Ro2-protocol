package dev.maul

import android.content.Context
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import uniffi.maul_ffi.Client
import uniffi.maul_ffi.DeviceKind

/**
 * How [Maul.auto] chooses where a reply comes from. Data only ever goes to
 * the paired hub and the [fallbacks] you list.
 *
 * ```
 * val policy = Policy(fallbacks = listOf(myProvider))
 * ```
 */
data class Policy(
    val fallbacks: List<ReplySource> = emptyList(),
    val firstDeltaTimeoutMillis: Long = 30_000,
)

/**
 * A model you can ask for replies.
 *
 * ```
 * maul.auto().generate(listOf(Message(Message.Role.USER, "Hi"))).collect { }
 * ```
 */
class MaulModel internal constructor(
    private val sources: List<ReplySource>,
    private val policy: Policy,
) {
    /**
     * Streams a reply, falling back as the [Policy] allows.
     *
     * ```
     * model.generate(messages).collect { print(it.content.orEmpty()) }
     * ```
     */
    fun generate(messages: List<Message>, options: GenerateOptions = GenerateOptions()): Flow<Delta> =
        fallback(sources, policy.firstDeltaTimeoutMillis, messages, options)
}

/**
 * This device and the hub it has paired with.
 *
 * ```
 * val maul = Maul.connect(context)
 * maul.pair(scannedLink)
 * maul.auto().generate(messages).collect { print(it.content.orEmpty()) }
 * ```
 */
class Maul internal constructor(
    private val client: Client,
    private val store: StateStore,
) {
    /**
     * The paired hub's name, if any.
     *
     * ```
     * status.text = maul.hubName ?: "Not paired"
     * ```
     */
    val hubName: String? get() = client.hubName()

    /**
     * Pairs with the hub that showed [link], waiting for its approval.
     *
     * ```
     * try { maul.pair(link) } catch (e: MaulException.Refused) { show(e.reason) }
     * ```
     */
    suspend fun pair(link: String) {
        client.pair(link)
        store.save(client.exportState())
    }

    /**
     * A model that asks the paired hub first.
     *
     * ```
     * val model = maul.auto(Policy(firstDeltaTimeoutMillis = 10_000))
     * ```
     */
    fun auto(policy: Policy = Policy()): MaulModel =
        MaulModel(listOf(ReplySource(::ask)) + policy.fallbacks, policy)

    private fun ask(messages: List<Message>, options: GenerateOptions): Flow<Delta> = flow {
        client.respond(body(messages, options), options.maxOutputTokens.toUInt()).use { reply ->
            while (true) {
                val next = reply.next() ?: break
                emit(Delta(next.content, next.reasoning, next.toolCallsJson))
            }
        }
    }

    companion object {
        /**
         * Restores this app's identity and pairing, or creates an identity.
         *
         * ```
         * val maul = Maul.connect(context, displayName = "My phone")
         * ```
         */
        fun connect(context: Context, displayName: String = "Android device"): Maul =
            open(KeystoreStateStore(context), displayName)

        internal fun open(store: StateStore, displayName: String): Maul {
            val client = store.load()?.let { Client.restore(it) }
                ?: Client.create(displayName, DeviceKind.ANDROID).also { store.save(it.exportState()) }
            return Maul(client, store)
        }
    }
}

/** The OpenAI request body. Written by hand: `org.json` is a stub in unit tests. */
internal fun body(messages: List<Message>, options: GenerateOptions): String {
    val list = messages.joinToString(",") {
        """{"role":"${it.role.name.lowercase()}","content":${quote(it.content)}}"""
    }
    val tools = options.toolsJson?.let { ""","tools":$it""" }.orEmpty()
    return """{"messages":[$list],"max_tokens":${options.maxOutputTokens}$tools}"""
}

private fun quote(text: String): String = buildString {
    append('"')
    for (c in text) {
        when {
            c == '"' || c == '\\' -> append('\\').append(c)
            c < ' ' -> append("\\u%04x".format(c.code))
            else -> append(c)
        }
    }
    append('"')
}

package dev.maul

import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.buffer
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.produceIn
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.maul_ffi.MaulException

/**
 * One chat message.
 *
 * ```
 * val message = Message(Message.Role.USER, "Hello")
 * ```
 */
data class Message(val role: Role, val content: String) {
    /** Who wrote a message: `Message.Role.SYSTEM`, `USER` or `ASSISTANT`. */
    enum class Role { SYSTEM, USER, ASSISTANT }
}

/**
 * Settings for one reply.
 *
 * ```
 * val options = GenerateOptions(maxOutputTokens = 256)
 * ```
 */
data class GenerateOptions(
    val maxOutputTokens: Int = 512,
    /** OpenAI `tools`, as a JSON array. */
    val toolsJson: String? = null,
)

/**
 * One piece of a streamed reply.
 *
 * ```
 * model.generate(messages).collect { print(it.content.orEmpty()) }
 * ```
 */
data class Delta(
    val content: String? = null,
    val reasoning: String? = null,
    /** OpenAI `tool_calls` fragments, as a JSON array. */
    val toolCallsJson: String? = null,
)

/**
 * Anything that can stream a reply: a hub, a test double, or your provider.
 *
 * ```
 * val fake = ReplySource { _, _ -> flowOf(Delta("hi")) }
 * ```
 */
fun interface ReplySource {
    /** Streams the reply to [messages]. */
    fun generate(messages: List<Message>, options: GenerateOptions): Flow<Delta>
}

/**
 * No source gave a first delta. The cause is the last failure.
 *
 * ```
 * catch (e: ExhaustedException) { log(e.cause) }
 * ```
 */
class ExhaustedException(cause: Throwable?) : Exception("no source replied", cause)

/**
 * Tries each source until one starts replying, with the Rust client's rules:
 * move on after an error or no first delta in time, except `unauthorized`.
 * After a reply has started, a failure is thrown.
 */
internal fun fallback(
    sources: List<ReplySource>,
    firstDeltaTimeoutMillis: Long,
    messages: List<Message>,
    options: GenerateOptions,
): Flow<Delta> = flow {
    var last: Throwable? = null
    for (source in sources) {
        var started = false
        try {
            coroutineScope {
                val replies: ReceiveChannel<Delta> =
                    source.generate(messages, options).buffer().produceIn(this)
                try {
                    var next = withTimeoutOrNull(firstDeltaTimeoutMillis) { replies.receiveCatching() }
                        ?: throw FirstDeltaTimeout()
                    while (!next.isClosed) {
                        started = true
                        emit(next.getOrThrow())
                        next = replies.receiveCatching()
                    }
                    next.exceptionOrNull()?.let { throw it }
                } finally {
                    replies.cancel()
                }
            }
            return@flow
        } catch (e: Exception) {
            if (e is kotlinx.coroutines.CancellationException) throw e
            if (started || (e is MaulException.Refused && e.code == "unauthorized")) throw e
            last = e
        }
    }
    throw ExhaustedException(last)
}

private class FirstDeltaTimeout : Exception("no first delta in time")

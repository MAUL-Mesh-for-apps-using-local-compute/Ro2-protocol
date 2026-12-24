package dev.maul.sample

import android.app.Activity
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import dev.maul.Maul
import dev.maul.Message
import dev.maul.nearbyHubs
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/** Shows nearby hubs. Paste a hub's pairing link, then send "Hello". */
class MainActivity : Activity() {
    private val scope = MainScope()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val maul = Maul.connect(this)
        val link = EditText(this).apply { hint = "maul://pair?..." }
        val output = TextView(this).apply { text = maul.hubName ?: "Not paired" }
        val nearby = TextView(this).apply { text = "Nearby hubs: none yet" }
        scope.launch {
            nearbyHubs(this@MainActivity).collect { hubs ->
                val names = hubs.joinToString { it.name }.ifEmpty { "none" }
                nearby.text = "Nearby hubs: $names"
            }
        }
        fun button(label: String, action: suspend () -> Unit) = Button(this).apply {
            text = label
            setOnClickListener {
                scope.launch {
                    runCatching { action() }.onFailure { output.text = it.message }
                }
            }
        }
        val pair = button("Pair") {
            maul.pair(link.text.toString())
            output.text = "Paired with ${maul.hubName}"
        }
        val send = button("Say hello") {
            output.text = ""
            maul.auto().generate(listOf(Message(Message.Role.USER, "Hello")))
                .collect { output.append(it.content.orEmpty()) }
        }
        setContentView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                fitsSystemWindows = true
                listOf(nearby, link, pair, send, output).forEach(::addView)
            },
        )
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }
}

package dev.maul

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.launch

/**
 * A hub heard on the local network. The name and ID are only what the hub
 * claims; pairing is still what proves who it is.
 *
 * ```
 * nearbyHubs(context).collect { hubs -> show(hubs) }
 * ```
 */
data class NearbyHub(val nodeId: String, val name: String)

internal fun nearbyHub(attributes: Map<String, ByteArray?>): NearbyHub? {
    val node = attributes["node"]?.decodeToString()
    if (node.isNullOrEmpty()) return null
    return NearbyHub(node, attributes["name"]?.decodeToString().orEmpty())
}

private const val SERVICE_TYPE = "_maul._udp"

private sealed interface Change {
    data class Found(val service: NsdServiceInfo) : Change

    data class Lost(val serviceName: String) : Change
}

/**
 * Lists the hubs on this network, again each time the list changes. Listening
 * stops when collection does. If discovery cannot start the flow ends;
 * pairing by QR code still works.
 *
 * ```
 * nearbyHubs(context).collect { hubs -> println(hubs.map { it.name }) }
 * ```
 */
@Suppress("DEPRECATION") // resolveService: its replacement needs API 34.
fun nearbyHubs(context: Context): Flow<List<NearbyHub>> = channelFlow {
    val nsd = context.applicationContext.getSystemService(Context.NSD_SERVICE) as NsdManager
    val changes = Channel<Change>(Channel.UNLIMITED)
    val listener = object : NsdManager.DiscoveryListener {
        override fun onServiceFound(service: NsdServiceInfo) {
            changes.trySend(Change.Found(service))
        }

        override fun onServiceLost(service: NsdServiceInfo) {
            changes.trySend(Change.Lost(service.serviceName))
        }

        override fun onStartDiscoveryFailed(type: String, errorCode: Int) {
            changes.close()
        }

        override fun onStopDiscoveryFailed(type: String, errorCode: Int) {}

        override fun onDiscoveryStarted(type: String) {}

        override fun onDiscoveryStopped(type: String) {}
    }
    nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)

    launch {
        val hubs = mutableMapOf<String, NearbyHub>()
        // Older Android resolves only one service at a time.
        for (change in changes) {
            when (change) {
                is Change.Lost -> hubs.remove(change.serviceName)
                is Change.Found -> {
                    val resolved = CompletableDeferred<NsdServiceInfo?>()
                    nsd.resolveService(
                        change.service,
                        object : NsdManager.ResolveListener {
                            override fun onServiceResolved(service: NsdServiceInfo) {
                                resolved.complete(service)
                            }

                            override fun onResolveFailed(service: NsdServiceInfo, errorCode: Int) {
                                resolved.complete(null)
                            }
                        },
                    )
                    val hub = resolved.await()?.let { nearbyHub(it.attributes) } ?: continue
                    hubs[change.service.serviceName] = hub
                }
            }
            send(hubs.values.distinct().sortedBy { it.nodeId })
        }
        this@channelFlow.close()
    }

    awaitClose {
        // Throws if discovery never started.
        runCatching { nsd.stopServiceDiscovery(listener) }
    }
}

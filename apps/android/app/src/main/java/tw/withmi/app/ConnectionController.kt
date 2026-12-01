package tw.withmi.app

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.os.SystemClock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import tw.withmi.kit.AgentConnection
import tw.withmi.kit.ClientInfo
import tw.withmi.kit.Message
import tw.withmi.kit.Platform
import tw.withmi.kit.ReconnectMachine
import tw.withmi.kit.ReconnectMachine.Effect
import tw.withmi.kit.ReconnectMachine.Hint
import tw.withmi.kit.ReconnectMachine.Input
import tw.withmi.kit.ReconnectMachine.State
import tw.withmi.kit.PairingUri
import tw.withmi.kit.VersionRange

/**
 * 把 ReconnectMachine 的 Effect 變成真的動作：連線、計時、心跳、mDNS、網路監看。
 * 與 iOS 的 ConnectionController 對應；全部在 main thread 上執行，狀態機不需要鎖。
 */
class ConnectionController(
    private val context: Context,
    private val store: PairingStore,
    private val pairing: Pairing,
    private val token: String,
) {
    data class Status(
        val state: String, val hint: String, val host: String?, val agentName: String?,
        val sessionId: String?, val rttMs: Double?, val connects: Int,
    )

    var onStatus: ((Status) -> Unit)? = null
    var onNeedsPairing: (() -> Unit)? = null
    /** Agent 送來的畫面資料（M2），原樣交給網頁 */
    var onUi: ((JsonElement) -> Unit)? = null
    /** Agent 送來的投射信令（M3），原樣交給網頁，不快取 */
    var onCast: ((JsonElement) -> Unit)? = null

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val machine = ReconnectMachine(pairing.hosts)
    private val discovery = Discovery(context)
    private val cm = context.getSystemService(ConnectivityManager::class.java)
    private var connection: AgentConnection? = null
    private var timer: Job? = null
    private var heartbeat: Job? = null
    private var status = Status("idle", "none", null, pairing.agentName, null, null, 0)
    private var generation = 0 // 舊連線的回呼一律丟掉
    // M1「斷 Wi-Fi 重連」量測：Wi-Fi 斷開／恢復的時刻（elapsedRealtime），重連成功後以遙測回報
    private var wifiUp: Boolean? = null
    private var wifiDownAt: Double? = null
    private var wifiRestoredAt: Double? = null

    private val netCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
            val wifi = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
            scope.launch { trackWifi(wifi); feed(Input.NetworkChanged(true)) }
        }

        override fun onLost(network: Network) {
            scope.launch { trackWifi(false); feed(Input.NetworkChanged(cm.activeNetwork != null)) }
        }
    }

    private val now get() = SystemClock.elapsedRealtime() / 1000.0

    fun start() {
        // 註冊後會立刻回呼一次目前的網路
        cm.registerDefaultNetworkCallback(netCallback)
        feed(Input.Start)
    }

    fun stop() {
        // 先讓進行中的連線回呼全部作廢：receiveLoop 被取消時不能再餵 Disconnected，否則狀態機會開新連線卻沒人關
        generation++
        timer?.cancel()
        heartbeat?.cancel()
        runCatching { cm.unregisterNetworkCallback(netCallback) }
        discovery.cancel()
        connection?.close()
        scope.cancel()
    }

    /** Widget 操作（媒體控制等）送到 Agent */
    fun sendWidgetAction(widget: String, action: String, args: JsonElement?) {
        val c = connection ?: return
        if (machine.state is State.Connected) c.send(Message.WidgetAction(widget, action, args))
    }

    /** 投射信令（M3）送到 Agent */
    fun sendCast(data: JsonElement) {
        val c = connection ?: return
        if (machine.state is State.Connected) c.send(Message.Cast(data))
    }

    /** 遙測（debug 面板 1.8）送到 Agent */
    fun sendTelemetry(data: JsonElement) {
        val c = connection ?: return
        if (machine.state is State.Connected) c.send(Message.Telemetry(data))
    }

    /** 只看 Wi-Fi：關 Wi-Fi 但有行動網路時預設網路仍在，不能用來量測 */
    private fun trackWifi(up: Boolean) {
        val was = wifiUp
        wifiUp = up
        if (was == null || was == up) return
        if (up) wifiRestoredAt = now else { wifiDownAt = now; wifiRestoredAt = null }
    }

    /** 重連成功後回報這次 Wi-Fi 中斷的時間（agent 端寫進事件 log，scripts/p1/wifi-reconnect-test.sh 分析） */
    private fun reportWifiReconnect() {
        val restored = wifiRestoredAt ?: return
        val d = mutableMapOf<String, JsonElement>(
            "kind" to JsonPrimitive("wifi_reconnect"),
            "restore_to_connected_ms" to JsonPrimitive(Math.round((now - restored) * 1000)),
        )
        wifiDownAt?.let { d["wifi_off_ms"] = JsonPrimitive(Math.round((restored - it) * 1000)) }
        wifiDownAt = null
        wifiRestoredAt = null
        sendTelemetry(JsonObject(d))
    }

    private fun feed(input: Input) {
        machine.handle(input, now).forEach(::run)
        publish()
    }

    private fun run(e: Effect) {
        when (e) {
            is Effect.Connect -> connect(e.host)
            Effect.Close -> {
                generation++
                connection?.close()
                connection = null
                heartbeat?.cancel()
            }
            Effect.SendPing -> connection?.send(Message.Ping(System.currentTimeMillis()))
            is Effect.Schedule -> {
                timer?.cancel()
                timer = scope.launch { delay((e.after * 1000).toLong()); feed(Input.TimerFired) }
            }
            Effect.StartDiscovery -> discovery.find(pairing.agentId) { hosts ->
                if (hosts.isEmpty()) feed(Input.DiscoveryFailed)
                else {
                    store.updateHosts(hosts + machine.hosts, limit = 4)
                    feed(Input.Discovered(hosts))
                }
            }
            is Effect.ShowHint -> if (e.hint == Hint.NeedsPairing) onNeedsPairing?.invoke()
        }
    }

    private fun connect(host: String) {
        val gen = ++generation
        connection?.close()
        val c = AgentConnection(PairingUri.wsUrl(host, pairing.port), pairing.fingerprint)
        connection = c
        status = status.copy(host = host)
        val hello = Message.Hello(VersionRange.CLIENT, client(context, store), token, listOf("telemetry", "ui", "cast"))
        scope.launch {
            val reply = try {
                c.handshake(hello)
            } catch (e: AgentConnection.ConnectException.Rejected) {
                if (gen == generation) feed(Input.Rejected(e.code)); return@launch
            } catch (e: AgentConnection.ConnectException.Failed) {
                if (gen == generation) feed(Input.ConnectFailed(e.kind)); return@launch
            }
            if (gen != generation) return@launch
            if (reply !is Message.HelloAck) { feed(Input.ConnectFailed(ReconnectMachine.FailureKind.OTHER)); return@launch }
            status = status.copy(agentName = reply.agent.agentName, sessionId = reply.sessionId, connects = status.connects + 1)
            feed(Input.ConnectSucceeded(reply.sessionId))
            reportWifiReconnect()
            startHeartbeat(reply.heartbeatMs)
            receiveLoop(c, gen)
        }
    }

    private fun startHeartbeat(intervalMs: Long) {
        heartbeat?.cancel()
        heartbeat = scope.launch {
            while (isActive) { delay(intervalMs); feed(Input.HeartbeatTick) }
        }
    }

    private fun receiveLoop(c: AgentConnection, gen: Int) {
        scope.launch {
            while (isActive) {
                val m = try { c.receive() } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    if (gen == generation) feed(Input.Disconnected); return@launch
                }
                if (gen != generation) return@launch
                when (m) {
                    is Message.Pong -> {
                        status = status.copy(rttMs = (System.currentTimeMillis() - m.t).toDouble())
                        feed(Input.PongReceived)
                    }
                    is Message.Ui -> onUi?.invoke(m.data)
                    is Message.Cast -> onCast?.invoke(m.data)
                    else -> {}
                }
            }
        }
    }

    private fun publish() {
        val state = when (machine.state) {
            State.Idle -> "idle"
            State.Offline -> "offline"
            is State.Connecting -> "connecting"
            is State.Connected -> "connected"
            is State.Waiting -> "waiting"
            State.Discovering -> "discovering"
            State.Stopped -> "stopped"
        }
        val hint = when (val h = machine.hint) {
            Hint.None -> "none"
            Hint.NoNetwork -> "no_network"
            is Hint.Unreachable -> if (h.suspectIsolation) "ap_isolation" else "unreachable"
            Hint.NeedsPairing -> "needs_pairing"
            Hint.NeedsUpdate -> "needs_update"
        }
        status = status.copy(state = state, hint = hint)
        onStatus?.invoke(status)
    }

    companion object {
        fun client(context: Context, store: PairingStore): ClientInfo {
            val pi = context.packageManager.getPackageInfo(context.packageName, 0)
            @Suppress("DEPRECATION")
            val code = if (Build.VERSION.SDK_INT >= 28) pi.longVersionCode else pi.versionCode.toLong()
            return ClientInfo(Platform.ANDROID, "${pi.versionName} ($code)", store.deviceId, "${Build.MANUFACTURER} ${Build.MODEL}")
        }
    }
}

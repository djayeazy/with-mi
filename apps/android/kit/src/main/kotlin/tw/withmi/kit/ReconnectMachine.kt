package tw.withmi.kit

import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow

/**
 * 重連狀態機（M1 1.6）。與 iOS 版 `WithMiKit/ReconnectMachine.swift` 逐條對應，規則改了兩邊要一起改。
 * 純邏輯、不碰網路：輸入事件、輸出要執行的動作（Effect），時間（秒）與亂數由外部注入。
 *
 * - 退避：0.5 s 起跳、每次加倍、上限 5 s，再乘上 ±20% jitter。上限 5 s 是為了 M1 門檻「Wi-Fi 恢復後 10 秒內重連」。
 * - 網路恢復、Agent 斷線：立刻重試，不等退避。
 * - QR 帶來的 IP 一輪都失敗、而且連續兩輪 → 改用 mDNS 以 agent id 重新解析 IP。
 * - 連線中每個心跳間隔送 ping；超過 2 個間隔沒收到 pong 就視為斷線。
 * - `unauthorized`：停止、回到配對；`unsupported_version`：停止、提示更新。
 * - 連續逾時（不是被拒）且 mDNS 也找不到 → 提示可能是 AP 隔離。
 */
class ReconnectMachine(
    hosts: List<String>,
    val policy: Policy = Policy(),
    /** 回傳 [0, 1) 的亂數；測試時固定 */
    private val random: () -> Double = { Math.random() },
) {
    data class Policy(
        val base: Double = 0.5,
        val cap: Double = 5.0,
        val jitter: Double = 0.2,
        val heartbeat: Double = 5.0,
        val missedPongs: Double = 2.0,
        val roundsBeforeDiscovery: Int = 2,
        val timeoutsForIsolationHint: Int = 3,
    )

    enum class FailureKind {
        /** TCP／TLS 逾時：對方沒回應（關機、換 IP、AP 隔離） */
        TIMEOUT,
        /** 連線被拒：主機在、但 Agent 沒在跑 */
        REFUSED,
        /** 憑證指紋不符 */
        PIN_MISMATCH,
        OTHER,
    }

    sealed class Hint {
        data object None : Hint()
        data object NoNetwork : Hint()
        data class Unreachable(val suspectIsolation: Boolean) : Hint()
        data object NeedsPairing : Hint()
        data object NeedsUpdate : Hint()
    }

    sealed class State {
        data object Idle : State()
        data object Offline : State()
        data class Connecting(val host: String) : State()
        data class Connected(val sessionId: String) : State()
        data class Waiting(val until: Double) : State()
        data object Discovering : State()
        /** 終止狀態：要使用者處理 */
        data object Stopped : State()
    }

    sealed class Input {
        data object Start : Input()
        data class NetworkChanged(val available: Boolean) : Input()
        data class ConnectSucceeded(val sessionId: String) : Input()
        data class ConnectFailed(val kind: FailureKind) : Input()
        data class Rejected(val code: ErrorCode) : Input()
        data object Disconnected : Input()
        data object TimerFired : Input()
        data object HeartbeatTick : Input()
        data object PongReceived : Input()
        data class Discovered(val hosts: List<String>) : Input()
        data object DiscoveryFailed : Input()
    }

    sealed class Effect {
        data class Connect(val host: String) : Effect()
        data object Close : Effect()
        data object SendPing : Effect()
        data class Schedule(val after: Double) : Effect()
        data object StartDiscovery : Effect()
        data class ShowHint(val hint: Hint) : Effect()
    }

    var state: State = State.Idle; private set
    var hint: Hint = Hint.None; private set
    var hosts: List<String> = hosts; private set

    private var hostIndex = 0
    private var triedThisRound = 0
    private var failedRounds = 0
    private var attempt = 0
    private var consecutiveTimeouts = 0
    private var lastPong = 0.0
    private var networkAvailable = true

    fun handle(input: Input, now: Double): List<Effect> {
        if (state is State.Stopped) return emptyList()
        return when (input) {
            Input.Start -> connectNow()

            is Input.NetworkChanged -> {
                networkAvailable = input.available
                if (!input.available) {
                    val wasConnected = state is State.Connected
                    state = State.Offline
                    (if (wasConnected) listOf(Effect.Close) else emptyList()) + setHint(Hint.NoNetwork)
                } else if (state is State.Connected) {
                    emptyList()
                } else {
                    // 網路回來：可能換了 Wi-Fi／IP，重設退避立刻試
                    resetBackoff()
                    connectNow()
                }
            }

            is Input.ConnectSucceeded -> {
                state = State.Connected(input.sessionId)
                lastPong = now
                resetBackoff()
                failedRounds = 0
                setHint(Hint.None)
            }

            is Input.ConnectFailed -> {
                if (state !is State.Connecting) return emptyList()
                consecutiveTimeouts = if (input.kind == FailureKind.TIMEOUT) consecutiveTimeouts + 1 else 0
                nextAfterFailure(now)
            }

            is Input.Rejected -> when (input.code) {
                ErrorCode.UNAUTHORIZED -> { state = State.Stopped; listOf(Effect.Close) + setHint(Hint.NeedsPairing) }
                ErrorCode.UNSUPPORTED_VERSION -> { state = State.Stopped; listOf(Effect.Close) + setHint(Hint.NeedsUpdate) }
                else -> if (state is State.Connecting) nextAfterFailure(now) else emptyList()
            }

            Input.Disconnected -> {
                if (state !is State.Connected) return emptyList()
                // Agent 重啟或 Wi-Fi 閃斷：先立刻重試同一個 host
                resetBackoff()
                connectNow()
            }

            Input.TimerFired -> {
                val s = state
                if (s !is State.Waiting || now < s.until - 0.001) emptyList() else connectNow()
            }

            Input.HeartbeatTick -> {
                if (state !is State.Connected) emptyList()
                else if (now - lastPong > policy.heartbeat * policy.missedPongs) {
                    resetBackoff()
                    listOf(Effect.Close) + connectNow()
                } else listOf(Effect.SendPing)
            }

            Input.PongReceived -> { lastPong = now; emptyList() }

            is Input.Discovered -> {
                if (state !is State.Discovering) return emptyList()
                // mDNS 找到的新 IP 放前面，舊的留著備用
                hosts = input.hosts + hosts.filter { it !in input.hosts }
                hostIndex = 0
                triedThisRound = 0
                failedRounds = 0
                connectNow()
            }

            Input.DiscoveryFailed -> {
                if (state !is State.Discovering) return emptyList()
                val isolation = consecutiveTimeouts >= policy.timeoutsForIsolationHint
                setHint(Hint.Unreachable(isolation)) + backoff(now)
            }
        }
    }

    private fun connectNow(): List<Effect> {
        if (!networkAvailable) {
            state = State.Offline
            return setHint(Hint.NoNetwork)
        }
        if (hosts.isEmpty()) {
            state = State.Discovering
            return listOf(Effect.StartDiscovery)
        }
        val host = hosts[hostIndex % hosts.size]
        state = State.Connecting(host)
        return listOf(Effect.Connect(host))
    }

    private fun nextAfterFailure(now: Double): List<Effect> {
        triedThisRound += 1
        hostIndex = (hostIndex + 1) % max(hosts.size, 1)
        if (triedThisRound < hosts.size) return connectNow() // 這一輪還有別的 IP 沒試
        triedThisRound = 0
        failedRounds += 1
        if (failedRounds >= policy.roundsBeforeDiscovery) {
            failedRounds = 0
            state = State.Discovering
            return listOf(Effect.StartDiscovery)
        }
        return backoff(now)
    }

    private fun backoff(now: Double): List<Effect> {
        attempt += 1
        val d = delay(attempt, policy, random())
        state = State.Waiting(now + d)
        return listOf(Effect.Schedule(d))
    }

    private fun resetBackoff() {
        attempt = 0
        triedThisRound = 0
    }

    private fun setHint(h: Hint): List<Effect> {
        if (h == hint) return emptyList()
        hint = h
        return listOf(Effect.ShowHint(h))
    }

    companion object {
        /** 第 n 次退避的等待秒數（n 從 1 開始） */
        fun delay(attempt: Int, policy: Policy, random: Double): Double {
            val raw = min(policy.cap, policy.base * 2.0.pow(max(attempt, 1) - 1))
            return raw * (1 + policy.jitter * (random * 2 - 1))
        }
    }
}

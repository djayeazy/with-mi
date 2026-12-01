package tw.withmi.kit

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import tw.withmi.kit.ReconnectMachine.Effect
import tw.withmi.kit.ReconnectMachine.FailureKind
import tw.withmi.kit.ReconnectMachine.Hint
import tw.withmi.kit.ReconnectMachine.Input
import tw.withmi.kit.ReconnectMachine.State

/** 與 iOS ReconnectMachineTests 同一組情境 */
class ReconnectMachineTest {
    private fun machine(hosts: List<String> = listOf("10.0.0.2")) = ReconnectMachine(hosts, random = { 0.5 }) // jitter 歸零

    @Test
    fun 退避加倍且有上限() {
        val p = ReconnectMachine.Policy()
        assertEquals(0.5, ReconnectMachine.delay(1, p, 0.5), 1e-9)
        assertEquals(1.0, ReconnectMachine.delay(2, p, 0.5), 1e-9)
        assertEquals(4.0, ReconnectMachine.delay(4, p, 0.5), 1e-9)
        assertEquals(5.0, ReconnectMachine.delay(10, p, 0.5), 1e-9)
        assertEquals(4.0, ReconnectMachine.delay(10, p, 0.0), 1e-9)
        assertEquals(6.0, ReconnectMachine.delay(10, p, 0.999999), 1e-4)
    }

    @Test
    fun 連線成功後心跳() {
        val m = machine()
        assertEquals(listOf(Effect.Connect("10.0.0.2")), m.handle(Input.Start, 0.0))
        assertEquals(emptyList(), m.handle(Input.ConnectSucceeded("s"), 0.1))
        assertEquals(listOf(Effect.SendPing), m.handle(Input.HeartbeatTick, 5.0))
        m.handle(Input.PongReceived, 5.02)
        assertEquals(listOf(Effect.SendPing), m.handle(Input.HeartbeatTick, 10.0))
    }

    @Test
    fun 收不到pong視為斷線並立刻重連() {
        val m = machine()
        m.handle(Input.Start, 0.0)
        m.handle(Input.ConnectSucceeded("s"), 0.0)
        m.handle(Input.HeartbeatTick, 5.0)
        assertEquals(listOf(Effect.Close, Effect.Connect("10.0.0.2")), m.handle(Input.HeartbeatTick, 10.5))
    }

    @Test
    fun 多個IP逐一嘗試_兩輪失敗後改用mDNS() {
        val m = machine(listOf("a", "b"))
        assertEquals(listOf(Effect.Connect("a")), m.handle(Input.Start, 0.0))
        assertEquals(listOf(Effect.Connect("b")), m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 1.0))
        assertEquals(listOf(Effect.Schedule(0.5)), m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 2.0))
        assertEquals(listOf(Effect.Connect("a")), m.handle(Input.TimerFired, 2.5))
        m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 3.0)
        assertEquals(listOf(Effect.StartDiscovery), m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 4.0))
        assertEquals(listOf(Effect.Connect("c")), m.handle(Input.Discovered(listOf("c")), 4.5))
        assertEquals(listOf("c", "a", "b"), m.hosts)
    }

    @Test
    fun 連續逾時且mDNS找不到_提示AP隔離() {
        val m = machine(listOf("a"))
        m.handle(Input.Start, 0.0)
        m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 1.0)
        m.handle(Input.TimerFired, 1.5)
        m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 2.0)
        m.handle(Input.DiscoveryFailed, 2.0)
        assertEquals(Hint.Unreachable(false), m.hint)
        m.handle(Input.TimerFired, 10.0)
        m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 11.0)
        m.handle(Input.TimerFired, 20.0)
        assertEquals(listOf(Effect.StartDiscovery), m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), 21.0))
        assertEquals(Effect.ShowHint(Hint.Unreachable(true)), m.handle(Input.DiscoveryFailed, 22.0).first())
    }

    @Test
    fun 被拒絕連線不算AP隔離() {
        val m = machine(listOf("a"))
        m.handle(Input.Start, 0.0)
        for (i in 1..40) {
            val t = i.toDouble()
            when (m.state) {
                is State.Connecting -> m.handle(Input.ConnectFailed(FailureKind.REFUSED), t)
                is State.Waiting -> m.handle(Input.TimerFired, t + 100)
                State.Discovering -> m.handle(Input.DiscoveryFailed, t)
                else -> {}
            }
        }
        assertEquals(Hint.Unreachable(false), m.hint)
    }

    @Test
    fun token無效_停止重試回到配對() {
        val m = machine()
        m.handle(Input.Start, 0.0)
        assertEquals(listOf(Effect.Close, Effect.ShowHint(Hint.NeedsPairing)), m.handle(Input.Rejected(ErrorCode.UNAUTHORIZED), 1.0))
        assertEquals(State.Stopped, m.state)
        assertEquals(emptyList(), m.handle(Input.NetworkChanged(true), 2.0))
    }

    @Test
    fun 版本不合_提示更新() {
        val m = machine()
        m.handle(Input.Start, 0.0)
        assertEquals(listOf(Effect.Close, Effect.ShowHint(Hint.NeedsUpdate)), m.handle(Input.Rejected(ErrorCode.UNSUPPORTED_VERSION), 1.0))
    }

    @Test
    fun 斷網時不嘗試_網路恢復立刻連() {
        val m = machine()
        m.handle(Input.Start, 0.0)
        m.handle(Input.ConnectSucceeded("s"), 0.0)
        assertEquals(listOf(Effect.Close, Effect.ShowHint(Hint.NoNetwork)), m.handle(Input.NetworkChanged(false), 1.0))
        assertEquals(State.Offline, m.state)
        assertEquals(listOf(Effect.Connect("10.0.0.2")), m.handle(Input.NetworkChanged(true), 31.0))
    }

    /** M1 門檻：斷 Wi-Fi 30 秒後恢復，10 秒內重連；最壞情況只靠退避計時器、jitter 取最慢 */
    @Test
    fun 斷網30秒_只靠退避也在10秒內重連() {
        val m = ReconnectMachine(listOf("a", "b"), random = { 0.999999 })
        var t = 0.0
        m.handle(Input.Start, t)
        m.handle(Input.ConnectSucceeded("s"), t)
        t = 1.0
        var effects = m.handle(Input.Disconnected, t)
        val wifiBack = 31.0
        var reconnectedAt: Double? = null
        var guardCount = 0
        while (reconnectedAt == null && guardCount++ < 1000) {
            val e = effects.firstOrNull { it is Effect.Connect || it is Effect.Schedule || it is Effect.StartDiscovery } ?: break
            effects = when (e) {
                is Effect.Connect -> {
                    t += 0.2
                    if (t >= wifiBack) { reconnectedAt = t; m.handle(Input.ConnectSucceeded("s2"), t) }
                    else m.handle(Input.ConnectFailed(FailureKind.TIMEOUT), t)
                }
                is Effect.Schedule -> { t += e.after; m.handle(Input.TimerFired, t) }
                else -> { t += 2; if (t >= wifiBack) m.handle(Input.Discovered(listOf("a")), t) else m.handle(Input.DiscoveryFailed, t) }
            }
        }
        val r = assertNotNull(reconnectedAt)
        assertTrue(r - wifiBack <= 10, "Wi-Fi 恢復後 ${r - wifiBack} 秒才重連")
    }

    /** M1 門檻：Agent 重啟後 10 秒內重連（Agent 停 3 秒，期間連線被拒） */
    @Test
    fun Agent重啟3秒_快速重連() {
        val m = machine()
        m.handle(Input.Start, 0.0)
        m.handle(Input.ConnectSucceeded("s"), 0.0)
        var t = 10.0
        val agentBack = 13.0
        var effects = m.handle(Input.Disconnected, t)
        var done: Double? = null
        repeat(100) {
            if (done != null) return@repeat
            effects = when (val e = effects.firstOrNull() ?: return@repeat) {
                is Effect.Connect -> {
                    t += 0.05
                    if (t >= agentBack) { done = t; emptyList() } else m.handle(Input.ConnectFailed(FailureKind.REFUSED), t)
                }
                is Effect.Schedule -> { t += e.after; m.handle(Input.TimerFired, t) }
                Effect.StartDiscovery -> { t += 2; m.handle(Input.Discovered(listOf("10.0.0.2")), t) }
                else -> effects.drop(1)
            }
        }
        assertTrue(assertNotNull(done) - agentBack < 7)
    }
}

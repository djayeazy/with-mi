package tw.withmi.kit

import java.io.File
import java.nio.file.Files
import java.util.concurrent.TimeUnit
import kotlin.random.Random
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.fail
import kotlinx.coroutines.runBlocking

/**
 * 真的啟動 Rust 版 Agent（withmi-agentd），用 Kotlin 的 pinning 與協定實作去配對、交握。
 * 需要先 `cargo build -p withmi-agent-core --bin withmi-agentd`；找不到執行檔時跳過（與 Swift 版相同）。
 * 執行檔位置可用環境變數 WITHMI_AGENTD 指定（git worktree 沒有自己的 target/ 時用）。
 */
class AgentIntegrationTest {
    private val agentd = File(System.getenv("WITHMI_AGENTD") ?: File(ProtocolTest.repo, "target/debug/withmi-agentd").path)
    private var process: Process? = null
    private lateinit var uri: PairingUri
    private val port = Random.nextInt(48000, 49000)
    private val client = ClientInfo(Platform.TEST, "it", "KOTLIN-IT", "Kotlin 測試")
    private val url get() = "wss://127.0.0.1:$port/ws"

    @BeforeTest
    fun setUp() {
        if (!agentd.canExecute()) return
        val data = Files.createTempDirectory("withmi-it").toFile()
        val p = ProcessBuilder(agentd.path, "--data", data.path, "--port", "$port", "--pair")
            .redirectError(ProcessBuilder.Redirect.DISCARD).start()
        process = p
        val line = p.inputStream.bufferedReader().lineSequence().first { it.startsWith("WITHMI_PAIR_URI ") }
        uri = PairingUri.parse(line.removePrefix("WITHMI_PAIR_URI "))
    }

    @AfterTest
    fun tearDown() {
        process?.destroy()
        process?.waitFor(5, TimeUnit.SECONDS)
    }

    private fun skip(): Boolean {
        if (process == null) println("SKIP：沒有 $agentd，先 cargo build")
        return process == null
    }

    @Test
    fun 配對後交握與心跳() = runBlocking {
        if (skip()) return@runBlocking
        val c1 = AgentConnection(url, uri.fingerprint)
        val ok = assertIs<Message.PairOk>(c1.handshake(Message.PairRequest(VersionRange.CLIENT, client, uri.secret)))
        assertEquals(uri.agentId, ok.agent.agentId)
        c1.close()

        val c2 = AgentConnection(url, uri.fingerprint)
        val ack = assertIs<Message.HelloAck>(c2.handshake(Message.Hello(VersionRange.CLIENT, client, ok.token, emptyList())))
        assertEquals(1, ack.protocol)
        assertEquals(5000, ack.heartbeatMs)
        c2.send(Message.Ping(7))
        assertEquals(7, assertIs<Message.Pong>(c2.receive()).t)
        c2.close()
    }

    @Test
    fun 指紋不符在TLS階段被拒() = runBlocking {
        if (skip()) return@runBlocking
        val c = AgentConnection(url, uri.fingerprint.reversed())
        try {
            c.handshake(Message.PairRequest(VersionRange.CLIENT, client, uri.secret))
            fail("指紋不符卻連上了")
        } catch (e: AgentConnection.ConnectException.Failed) {
            assertEquals(ReconnectMachine.FailureKind.PIN_MISMATCH, e.kind)
        }
    }

    @Test
    fun 錯誤token被拒() = runBlocking {
        if (skip()) return@runBlocking
        val c = AgentConnection(url, uri.fingerprint)
        try {
            c.handshake(Message.Hello(VersionRange.CLIENT, client, "wrong", emptyList()))
            fail("錯誤 token 卻通過")
        } catch (e: AgentConnection.ConnectException.Rejected) {
            assertEquals(ErrorCode.UNAUTHORIZED, e.code)
        }
    }

    @Test
    fun Agent沒在跑_分類為被拒() = runBlocking {
        if (skip()) return@runBlocking
        val c = AgentConnection("wss://127.0.0.1:1/ws", uri.fingerprint)
        try {
            c.handshake(Message.Ping(1))
            fail()
        } catch (e: AgentConnection.ConnectException.Failed) {
            assertEquals(ReconnectMachine.FailureKind.REFUSED, e.kind)
        }
    }
}

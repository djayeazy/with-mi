package tw.withmi.kit

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json

class ProtocolTest {
    companion object {
        val repo = File(System.getProperty("withmi.repo") ?: "../../..")
        /** packages/protocol/fixtures：與 Rust、Swift 共用的相容性基準 */
        val fixtures = File(repo, "packages/protocol/fixtures")
    }

    @Test
    fun fixtures_來回轉換語意不變() {
        val files = fixtures.listFiles { f -> f.extension == "json" }!!
        assertTrue(files.size >= 12, "fixtures 只有 ${files.size} 個")
        for (f in files) {
            val text = f.readText()
            assertEquals(Json.parseToJsonElement(text), Json.parseToJsonElement(Message.parse(text).toJson()), f.name)
        }
    }

    @Test
    fun 未知種類解析失敗() {
        assertFailsWith<ProtocolException> { Message.parse("""{"type":"nope"}""") }
        assertFailsWith<ProtocolException> { Message.parse("not json") }
    }

    @Test
    fun 配對URI_解析Rust產生的內容() {
        // 與 apps/agent/core/src/discovery.rs、Swift ProtocolTests 同一組輸入
        val fp = "ab".repeat(32)
        val u = PairingUri.parse("withmi://pair?v=1&id=A1&n=Wei%20%E7%9A%84%20Mac&h=192.168.50.108%2C10.0.0.2&p=47800&fp=$fp&s=Xy3&ttl=120")
        assertEquals("Wei 的 Mac", u.agentName)
        assertEquals(listOf("192.168.50.108", "10.0.0.2"), u.hosts)
        assertEquals(47800, u.port)
        assertEquals("Xy3", u.secret)
        assertEquals("wss://10.0.0.2:47800/ws", u.url("10.0.0.2"))
        assertEquals("wss://[fe80::1]:47800/ws", u.url("fe80::1"))
    }

    @Test
    fun 配對URI_錯誤內容被拒() {
        assertFailsWith<PairingUri.ParseException> { PairingUri.parse("https://example.com") }
        assertFailsWith<PairingUri.ParseException> { PairingUri.parse("withmi://pair?v=2&id=A&h=1.2.3.4&p=1&fp=${"a".repeat(64)}&s=x") }
        assertFailsWith<PairingUri.ParseException> { PairingUri.parse("withmi://pair?v=1&id=A&h=1.2.3.4&p=1&fp=short&s=x") }
    }
}

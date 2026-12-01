package tw.withmi.kit

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put

// With Mi 訊息協定 v1 的 Kotlin 版。權威定義在 packages/protocol/src/lib.rs，
// 測試會讀同一組 packages/protocol/fixtures/*.json 確認三邊（Rust、Swift、Kotlin）一致。

data class VersionRange(val min: Long, val max: Long) {
    companion object {
        val CLIENT = VersionRange(1, 1)
    }
}

enum class Platform(val wire: String) { IOS("ios"), ANDROID("android"), MACOS("macos"), WINDOWS("windows"), TEST("test") }

data class ClientInfo(val platform: Platform, val appVersion: String, val deviceId: String, val deviceName: String)

data class AgentInfo(val agentId: String, val agentName: String, val agentVersion: String)

enum class ErrorCode(val wire: String) {
    BAD_REQUEST("bad_request"), UNSUPPORTED_VERSION("unsupported_version"), UNAUTHORIZED("unauthorized"),
    PAIRING_REJECTED("pairing_rejected"), INTERNAL("internal");

    companion object {
        fun of(s: String) = entries.firstOrNull { it.wire == s } ?: throw ProtocolException("未知的錯誤碼：$s")
    }
}

class ProtocolException(message: String) : Exception(message)

sealed class Message {
    data class Hello(val protocol: VersionRange, val client: ClientInfo, val token: String, val caps: List<String>) : Message()
    data class HelloAck(val protocol: Long, val agent: AgentInfo, val caps: List<String>, val sessionId: String, val heartbeatMs: Long) : Message()
    data class PairRequest(val protocol: VersionRange, val client: ClientInfo, val secret: String) : Message()
    data class PairOk(val protocol: Long, val agent: AgentInfo, val token: String) : Message()
    data class Ping(val t: Long) : Message()
    data class Pong(val t: Long, val peerT: Long) : Message()
    /** 遙測內容是任意 JSON */
    data class Telemetry(val data: JsonElement) : Message()
    /** Agent → 手機：畫面資料（M2），原樣交給網頁 */
    data class Ui(val data: JsonElement) : Message()
    /** 雙向：視窗投射的 WebRTC 信令（M3），原樣轉送 */
    data class Cast(val data: JsonElement) : Message()
    /** 手機 → Agent：Widget 操作 */
    data class WidgetAction(val widget: String, val action: String, val args: JsonElement? = null) : Message()
    data class Error(val code: ErrorCode, val message: String, val supported: VersionRange?) : Message()

    fun toJson(): String = encode(this).toString()

    companion object {
        fun parse(text: String): Message {
            val o = try {
                Json.parseToJsonElement(text).jsonObject
            } catch (e: Exception) {
                throw ProtocolException("不是 JSON 物件：${e.message}")
            }
            return try {
                decode(o)
            } catch (e: ProtocolException) {
                throw e
            } catch (e: Exception) {
                throw ProtocolException("欄位錯誤：${e.message}")
            }
        }

        private fun JsonObject.str(k: String) = get(k)?.jsonPrimitive?.content ?: throw ProtocolException("缺少 $k")
        private fun JsonObject.num(k: String) = get(k)?.jsonPrimitive?.long ?: throw ProtocolException("缺少 $k")
        private fun JsonObject.obj(k: String) = get(k)?.jsonObject ?: throw ProtocolException("缺少 $k")
        private fun JsonObject.caps() = get("caps")?.jsonArray?.map { it.jsonPrimitive.content } ?: emptyList()
        private fun range(o: JsonObject) = VersionRange(o.num("min"), o.num("max"))
        private fun client(o: JsonObject) = ClientInfo(
            Platform.entries.firstOrNull { it.wire == o.str("platform") } ?: throw ProtocolException("未知平台"),
            o.str("app_version"), o.str("device_id"), o.str("device_name"))
        private fun agent(o: JsonObject) = AgentInfo(o.str("agent_id"), o.str("agent_name"), o.str("agent_version"))

        private fun decode(o: JsonObject): Message = when (val type = o.str("type")) {
            "hello" -> Hello(range(o.obj("protocol")), client(o.obj("client")), o.str("token"), o.caps())
            "hello_ack" -> HelloAck(o.num("protocol"), agent(o.obj("agent")), o.caps(), o.str("session_id"), o.num("heartbeat_ms"))
            "pair_request" -> PairRequest(range(o.obj("protocol")), client(o.obj("client")), o.str("secret"))
            "pair_ok" -> PairOk(o.num("protocol"), agent(o.obj("agent")), o.str("token"))
            "ping" -> Ping(o.num("t"))
            "pong" -> Pong(o.num("t"), o.num("peer_t"))
            "telemetry" -> Telemetry(o["data"] ?: throw ProtocolException("缺少 data"))
            "ui" -> Ui(o["data"] ?: throw ProtocolException("缺少 data"))
            "cast" -> Cast(o["data"] ?: throw ProtocolException("缺少 data"))
            "widget_action" -> WidgetAction(o.str("widget"), o.str("action"), o["args"]?.takeIf { it !is JsonNull })
            "error" -> Error(ErrorCode.of(o.str("code")), o.str("message"), o["supported"]?.jsonObject?.let(::range))
            else -> throw ProtocolException("未知的訊息種類：$type")
        }

        private fun range(r: VersionRange) = buildJsonObject { put("min", r.min); put("max", r.max) }
        private fun client(c: ClientInfo) = buildJsonObject {
            put("platform", c.platform.wire); put("app_version", c.appVersion)
            put("device_id", c.deviceId); put("device_name", c.deviceName)
        }
        private fun agent(a: AgentInfo) = buildJsonObject {
            put("agent_id", a.agentId); put("agent_name", a.agentName); put("agent_version", a.agentVersion)
        }
        private fun caps(c: List<String>) = JsonArray(c.map(::JsonPrimitive))

        private fun encode(m: Message): JsonObject = buildJsonObject {
            when (m) {
                is Hello -> { put("type", "hello"); put("protocol", range(m.protocol)); put("client", client(m.client)); put("token", m.token); put("caps", caps(m.caps)) }
                is HelloAck -> { put("type", "hello_ack"); put("protocol", m.protocol); put("agent", agent(m.agent)); put("caps", caps(m.caps)); put("session_id", m.sessionId); put("heartbeat_ms", m.heartbeatMs) }
                is PairRequest -> { put("type", "pair_request"); put("protocol", range(m.protocol)); put("client", client(m.client)); put("secret", m.secret) }
                is PairOk -> { put("type", "pair_ok"); put("protocol", m.protocol); put("agent", agent(m.agent)); put("token", m.token) }
                is Ping -> { put("type", "ping"); put("t", m.t) }
                is Pong -> { put("type", "pong"); put("t", m.t); put("peer_t", m.peerT) }
                is Telemetry -> { put("type", "telemetry"); put("data", m.data) }
                is Ui -> { put("type", "ui"); put("data", m.data) }
                is Cast -> { put("type", "cast"); put("data", m.data) }
                is WidgetAction -> { put("type", "widget_action"); put("widget", m.widget); put("action", m.action); m.args?.let { put("args", it) } }
                is Error -> { put("type", "error"); put("code", m.code.wire); put("message", m.message); m.supported?.let { put("supported", range(it)) } }
            }
        }
    }
}

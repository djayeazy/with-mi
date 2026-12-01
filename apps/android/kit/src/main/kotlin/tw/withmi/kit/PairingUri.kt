package tw.withmi.kit

import java.net.URI
import java.net.URLDecoder

/**
 * 配對 QR 的內容：`withmi://pair?v=1&id=..&n=..&h=ip1,ip2&p=..&fp=..&s=..&ttl=..`
 * 產生端在 apps/agent/core/src/discovery.rs。
 */
data class PairingUri(
    val agentId: String,
    val agentName: String,
    val hosts: List<String>,
    val port: Int,
    /** 憑證 SHA-256（小寫 hex） */
    val fingerprint: String,
    val secret: String,
) {
    class ParseException(message: String) : Exception(message)

    fun url(host: String) = wsUrl(host, port)

    companion object {
        fun parse(text: String): PairingUri {
            val u = try { URI(text) } catch (e: Exception) { throw ParseException("不是 URI") }
            if (u.scheme != "withmi" || u.host != "pair") throw ParseException("不是 With Mi 配對碼")
            val q = (u.rawQuery ?: "").split('&').filter { it.isNotEmpty() }.associate {
                val i = it.indexOf('=')
                val k = if (i < 0) it else it.substring(0, i)
                val v = if (i < 0) "" else URLDecoder.decode(it.substring(i + 1), "UTF-8")
                k to v
            }
            fun need(k: String) = q[k]?.takeIf { it.isNotEmpty() } ?: throw ParseException("缺少 $k")
            val v = need("v")
            if (v != "1") throw ParseException("不支援的版本 $v")
            val port = need("p").toIntOrNull()?.takeIf { it in 1..65535 } ?: throw ParseException("p 無效")
            val fp = need("fp").lowercase()
            if (fp.length != 64 || !fp.all { it in '0'..'9' || it in 'a'..'f' }) throw ParseException("fp 無效")
            return PairingUri(need("id"), q["n"] ?: "", need("h").split(','), port, fp, need("s"))
        }

        /** IPv6 位址要加中括號 */
        fun wsUrl(host: String, port: Int) = "wss://${if (':' in host) "[$host]" else host}:$port/ws"
    }
}

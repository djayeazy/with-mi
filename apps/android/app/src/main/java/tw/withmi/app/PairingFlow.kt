package tw.withmi.app

import android.content.Context
import tw.withmi.kit.AgentConnection
import tw.withmi.kit.Message
import tw.withmi.kit.PairingUri
import tw.withmi.kit.VersionRange

/** 用 QR 內容配對：逐一嘗試 QR 裡的 IP，第一個成功的就用它（與 iOS PairingFlow 相同） */
object PairingFlow {
    sealed class Result {
        data class Success(val pairing: Pairing) : Result()
        data class Failure(val detail: String) : Result()
    }

    suspend fun pair(context: Context, store: PairingStore, text: String): Result {
        val uri = try { PairingUri.parse(text) } catch (e: PairingUri.ParseException) {
            return Result.Failure("QR 內容無效：${e.message}")
        }
        var lastError = "QR 裡沒有可用的 IP"
        for (host in uri.hosts) {
            val c = AgentConnection(uri.url(host), uri.fingerprint, timeoutMs = 4_000)
            try {
                val reply = c.handshake(Message.PairRequest(VersionRange.CLIENT, ConnectionController.client(context, store), uri.secret))
                if (reply !is Message.PairOk) return Result.Failure("非預期回覆")
                // 成功的 IP 放第一個，其餘留著備用
                val p = Pairing(reply.agent.agentId, reply.agent.agentName, listOf(host) + uri.hosts.filter { it != host }, uri.port, uri.fingerprint)
                store.save(p, reply.token)
                return Result.Success(p)
            } catch (e: AgentConnection.ConnectException.Rejected) {
                return Result.Failure(e.message ?: "被拒絕")
            } catch (e: AgentConnection.ConnectException.Failed) {
                lastError = "$host：${e.kind}"
            } finally {
                c.close()
            }
        }
        return Result.Failure(lastError)
    }
}

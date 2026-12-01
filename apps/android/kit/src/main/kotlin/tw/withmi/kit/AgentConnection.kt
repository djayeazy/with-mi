package tw.withmi.kit


import java.net.SocketTimeoutException
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLHandshakeException
import javax.net.ssl.X509TrustManager
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withTimeout
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

/**
 * 憑證 pinning：不看 CA，只比對伺服器葉憑證 DER 的 SHA-256 是否等於配對時拿到的指紋。
 * 與 Rust 版 `PinnedVerifier`、Swift 版 `PinnedSessionDelegate` 規則相同。
 */
class PinnedTrustManager(fingerprint: String) : X509TrustManager {
    private val fingerprint = fingerprint.lowercase()

    override fun checkServerTrusted(chain: Array<out X509Certificate>, authType: String?) {
        val leaf = chain.firstOrNull() ?: throw CertificateException("沒有憑證")
        if (sha256Hex(leaf.encoded) != fingerprint) throw PinMismatch()
    }

    override fun checkClientTrusted(chain: Array<out X509Certificate>, authType: String?) = throw CertificateException("不接受客戶端憑證")
    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()

    class PinMismatch : CertificateException("憑證指紋不符")

    companion object {
        fun sha256Hex(der: ByteArray) = MessageDigest.getInstance("SHA-256").digest(der).joinToString("") { "%02x".format(it) }
    }
}

/**
 * 一條到 Agent 的 WebSocket 連線（wss + 指紋 pinning）。
 * 只負責「連上、交握、收發」；何時重連由 ReconnectMachine 決定。
 */
class AgentConnection(url: String, fingerprint: String, private val timeoutMs: Long = 5_000) {
    sealed class ConnectException(message: String) : Exception(message) {
        class Failed(val kind: ReconnectMachine.FailureKind, message: String) : ConnectException(message)
        class Rejected(val code: ErrorCode, message: String) : ConnectException(message)
    }

    private val inbox = Channel<Result<Message>>(Channel.UNLIMITED)
    private val opened = Channel<Result<Unit>>(1)
    private val socket: WebSocket

    init {
        val tm = PinnedTrustManager(fingerprint)
        val ssl = SSLContext.getInstance("TLS").apply { init(null, arrayOf(tm), null) }
        val client = OkHttpClient.Builder()
            .sslSocketFactory(ssl.socketFactory, tm)
            // 自簽憑證沒有對應的主機名稱；身分只靠指紋
            .hostnameVerifier { _, _ -> true }
            .connectTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .build()
        socket = client.newWebSocket(Request.Builder().url(url.replaceFirst("wss://", "https://")).build(), object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                opened.trySend(Result.success(Unit))
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                inbox.trySend(runCatching { Message.parse(text) })
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                inbox.trySend(Result.failure(Closed("關閉 $code $reason")))
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                webSocket.close(1000, null)
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                opened.trySend(Result.failure(t))
                inbox.trySend(Result.failure(t))
            }
        })
        client.dispatcher.executorService.shutdown() // 連線結束後執行緒自行收掉
    }

    class Closed(message: String) : Exception(message)

    fun send(m: Message): Boolean = socket.send(m.toJson())

    suspend fun receive(): Message = inbox.receive().getOrThrow()

    fun close() {
        socket.close(1000, null)
    }

    /** 送出交握訊息並等第一則回覆；錯誤一律轉成 ConnectException，讓狀態機分類。 */
    suspend fun handshake(first: Message): Message {
        try {
            withTimeout(timeoutMs) { opened.receive().getOrThrow() }
            send(first)
            val reply = withTimeout(timeoutMs) { receive() }
            if (reply is Message.Error) throw ConnectException.Rejected(reply.code, reply.message)
            return reply
        } catch (e: ConnectException) {
            throw e
        } catch (e: Throwable) {
            close()
            throw ConnectException.Failed(classify(e), e.toString())
        }
    }

    companion object {
        fun classify(e: Throwable): ReconnectMachine.FailureKind {
            var c: Throwable? = e
            while (c != null) {
                when (c) {
                    is PinnedTrustManager.PinMismatch -> return ReconnectMachine.FailureKind.PIN_MISMATCH
                    is java.net.ConnectException -> return ReconnectMachine.FailureKind.REFUSED
                    is SocketTimeoutException -> return ReconnectMachine.FailureKind.TIMEOUT
                    is kotlinx.coroutines.TimeoutCancellationException -> return ReconnectMachine.FailureKind.TIMEOUT
                }
                c = c.cause
            }
            return if (e is SSLHandshakeException) ReconnectMachine.FailureKind.PIN_MISMATCH else ReconnectMachine.FailureKind.OTHER
        }
    }
}

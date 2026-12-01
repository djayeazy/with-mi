package tw.withmi.p0

/**
 * SignalBridge — 網頁與信令伺服器之間的原生橋接（D-09 的實作）
 *
 * 為什麼信令要繞到原生層：
 *   頁面是從 https://appassets.androidplatform.net 載入的（D-06，為了 secure context），
 *   而 https 頁面內開 ws:// 連線會被 Chromium 當 mixed content 擋掉，
 *   且該限制無法用 setMixedContentMode 放行。
 *   → 由原生層（OkHttp）開 WebSocket，網頁只跟原生層講話，完全避開瀏覽器的安全模型。
 *
 * 流程：
 *   網頁 → WithMiNative.send(json)      → OkHttp WebSocket → 伺服器
 *   伺服器 → onMessage → evaluateJavascript("WithMiBridge._deliver(json)") → 網頁
 *
 * 執行緒：OkHttp 的回呼在自己的執行緒；evaluateJavascript 必須在 UI 執行緒，
 * 所以一律用 webView.post 包起來。
 */

import android.util.Log
import android.webkit.JavascriptInterface
import android.webkit.WebView
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

class SignalBridge(
    private val wsUrl: String,
    private val webView: WebView,
    private val deviceStatus: DeviceStatus,
) {
    private val client = OkHttpClient.Builder()
        // 不要讀取逾時：信令連線常常好幾秒沒有訊息，逾時會把它斷掉
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .pingInterval(20, TimeUnit.SECONDS)
        .build()

    private var socket: WebSocket? = null
    private val wsOpen = AtomicBoolean(false)
    private val pageReady = AtomicBoolean(false)
    private val closed = AtomicBoolean(false)

    // 頁面還沒載完就收到的訊息要留著，不能丟
    private val pendingToPage = ConcurrentLinkedQueue<String>()
    // WebSocket 還沒連上時網頁就想送的訊息也要留著
    private val pendingToServer = ConcurrentLinkedQueue<String>()

    fun connect() {
        val req = Request.Builder().url(wsUrl).build()
        socket = client.newWebSocket(req, object : WebSocketListener() {

            override fun onOpen(ws: WebSocket, response: Response) {
                Log.i(MainActivity.TAG, "WebSocket 已連上 $wsUrl")
                wsOpen.set(true)
                while (true) {
                    val m = pendingToServer.poll() ?: break
                    ws.send(m)
                }
                maybeNotifyOpened()
            }

            override fun onMessage(ws: WebSocket, text: String) {
                deliverToPage(text)
            }

            override fun onFailure(ws: WebSocket, t: Throwable, response: Response?) {
                // 這裡**不做自動重連**：P0 的量測不能有「中途斷線又接回來」的灰色狀態，
                // 斷了就讓它斷，log 留下證據，由分析階段判斷數據是否可用。
                Log.e(MainActivity.TAG, "WebSocket 失敗: ${t.message} resp=${response?.code}", t)
                wsOpen.set(false)
            }

            override fun onClosed(ws: WebSocket, code: Int, reason: String) {
                Log.w(MainActivity.TAG, "WebSocket 關閉 code=$code reason=$reason")
                wsOpen.set(false)
            }
        })
    }

    fun notifyPageReady() {
        pageReady.set(true)
        // 補送頁面載入前堆積的訊息
        while (true) {
            val m = pendingToPage.poll() ?: break
            evalDeliver(m)
        }
        maybeNotifyOpened()
    }

    /** 只有「頁面就緒」且「WebSocket 已連上」都成立時才通知網頁可以開始送訊息 */
    private fun maybeNotifyOpened() {
        if (pageReady.get() && wsOpen.get()) {
            webView.post {
                webView.evaluateJavascript("window.WithMiBridge && WithMiBridge._opened();", null)
            }
        }
    }

    private fun deliverToPage(text: String) {
        if (!pageReady.get()) {
            pendingToPage.add(text)
            return
        }
        evalDeliver(text)
    }

    private fun evalDeliver(text: String) {
        // 用 JSONObject.quote 做字串轉義，避免 SDP 裡的換行與引號把 JS 語法打斷
        val quoted = JSONObject.quote(text)
        webView.post {
            webView.evaluateJavascript(
                "window.WithMiBridge && WithMiBridge._deliver($quoted);", null
            )
        }
    }

    // ---------- 給網頁呼叫的介面（必須加 @JavascriptInterface）----------

    /** 網頁 → 伺服器 */
    @JavascriptInterface
    fun send(json: String) {
        val ws = socket
        if (ws == null || !wsOpen.get()) {
            pendingToServer.add(json)
            return
        }
        if (!ws.send(json)) {
            Log.w(MainActivity.TAG, "WebSocket 送出失敗（佇列已滿），訊息長度=${json.length}")
        }
    }

    @JavascriptInterface
    fun isConnected(): Boolean = wsOpen.get()

    /**
     * 裝置狀態 —— Web API 拿不到的部分。
     * 回傳 JSON 字串，欄位名與 shared-web/telemetry.js 的 _nativeStatus() 對應。
     */
    @JavascriptInterface
    fun deviceStatus(): String = deviceStatus.toJson()

    fun close() {
        if (closed.getAndSet(true)) return
        socket?.close(1000, "activity destroyed")
        client.dispatcher.executorService.shutdown()
    }
}

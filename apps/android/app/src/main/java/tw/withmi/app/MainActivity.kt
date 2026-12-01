package tw.withmi.app

import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.graphics.Color
import android.os.Bundle
import android.util.Log
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import androidx.webkit.WebViewAssetLoader
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.launch
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * 全螢幕 WebView（packages/web）＋原生連線層。與 iOS 的 MainViewController 對應。
 *
 * 網頁 ↔ 原生：
 *   原生 → 網頁：`WithMi.onStatus(status)`，status 見 ConnectionController.Status
 *   網頁 → 原生：`WithMiAndroid.postMessage(JSON 字串)`（packages/web/app.js 已處理兩種平台）
 *     scan        開相機掃配對 QR
 *     unpair      清除配對
 *     telemetry   {data} 轉送 Agent（debug 面板）
 *     widget_action {widget, action, args} 轉送 Agent（M2）
 *   Agent 的 `ui` 訊息 → `WithMi.onMessage(data)`
 *
 * 啟動參數 `--es pairURI withmi://...` 可跳過相機直接配對（模擬器與自動化測試用，只在 debug 版有效：
 * MainActivity 是 exported，正式版若接受任何 App 送來的配對碼，等於讓它把手機改配到別台電腦）：
 *   adb shell am start -n tw.withmi.app/.MainActivity --es pairURI 'withmi://pair?...'
 */
class MainActivity : ComponentActivity() {
    private lateinit var store: PairingStore
    private var webView: WebView? = null
    private var controller: ConnectionController? = null
    private var pageReady = false
    private var lastStatus: JsonObject = status("unpaired")
    /** 最近一次的 layout／scene／各 widget_data，網頁重新載入（含 renderer 重建）後重播 */
    private val uiCache = LinkedHashMap<String, String>()

    private val scan = registerForActivityResult(ScanContract()) { r -> r.contents?.let(::pair) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = PairingStore(this)
        // 看板用途：螢幕不自動關閉
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        // Android 15 起 target 35+ 強制 edge-to-edge；看板直接隱藏系統列，網頁自己用 safe-area（viewport-fit=cover）
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        createWebView()
        val uri = testPairUri(intent)
        if (uri != null) pair(uri) else startIfPaired()
    }

    // singleTask：App 已在執行時 am start 會走這裡，不會再進 onCreate
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        testPairUri(intent)?.let(::pair)
    }

    private fun testPairUri(i: Intent): String? {
        val debuggable = (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0
        return if (debuggable) i.getStringExtra("pairURI") else null
    }

    override fun onDestroy() {
        controller?.stop()
        super.onDestroy()
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createWebView() {
        pageReady = false
        val loader = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()
        val w = WebView(this)
        w.setBackgroundColor(Color.BLACK)
        w.settings.javaScriptEnabled = true
        w.settings.allowFileAccess = false
        w.settings.mediaPlaybackRequiresUserGesture = false
        w.addJavascriptInterface(Bridge(), "WithMiAndroid")
        w.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? =
                loader.shouldInterceptRequest(request.url)

            // 頁面只能留在內建的 appassets：外部網頁拿得到 WithMiAndroid 橋接，不能讓它載入
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                request.url.host != "appassets.androidplatform.net"

            override fun onPageFinished(view: WebView, url: String) {
                pageReady = true
                push(lastStatus)
                // layout 先送，場景與資料才有地方放
                uiCache.entries.sortedBy { if (it.key == "layout") 0 else 1 }.forEach { js(it.value) }
            }

            // WebView 的 renderer 被系統殺掉（記憶體不足）時重建，不讓整個 App 跟著當掉
            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                Log.w(TAG, "renderer 結束 didCrash=${detail.didCrash()}，重建 WebView")
                (view.parent as? ViewGroup)?.removeView(view)
                view.destroy()
                if (webView === view) createWebView()
                return true
            }
        }
        webView = w
        setContentView(w)
        w.loadUrl("https://appassets.androidplatform.net/assets/web/index.html")
    }

    private fun startIfPaired() {
        controller?.stop()
        controller = null
        val (p, token) = store.load() ?: run { push(status("unpaired")); return }
        val c = ConnectionController(this, store, p, token)
        c.onStatus = { s ->
            push(JsonObject(mapOf(
                "state" to JsonPrimitive(s.state), "hint" to JsonPrimitive(s.hint),
                "host" to (s.host?.let(::JsonPrimitive) ?: JsonNull),
                "agentName" to (s.agentName?.let(::JsonPrimitive) ?: JsonNull),
                "sessionId" to (s.sessionId?.let(::JsonPrimitive) ?: JsonNull),
                "rttMs" to (s.rttMs?.let(::JsonPrimitive) ?: JsonNull),
                "connects" to JsonPrimitive(s.connects),
            )))
        }
        c.onNeedsPairing = { store.clear() }
        c.onUi = ::pushUi
        c.onCast = { if (pageReady) js(JsonObject(mapOf("type" to JsonPrimitive("cast"), "data" to it)).toString()) }
        controller = c
        c.start()
    }

    private fun pair(uri: String) {
        push(status("pairing"))
        lifecycleScope.launch {
            when (val r = PairingFlow.pair(this@MainActivity, store, uri)) {
                is PairingFlow.Result.Success -> startIfPaired()
                is PairingFlow.Result.Failure -> push(status("unpaired", "pair_failed", r.detail))
            }
        }
    }

    private fun push(s: JsonObject) {
        lastStatus = s
        if (pageReady) webView?.evaluateJavascript("window.WithMi && WithMi.onStatus($s)", null)
    }

    private fun pushUi(v: JsonElement) {
        val o = v as? JsonObject
        val key = (o?.get("type")?.jsonPrimitive?.contentOrNull ?: "?") +
            (o?.get("widget")?.jsonPrimitive?.contentOrNull?.let { ":$it" } ?: "")
        val s = v.toString()
        uiCache[key] = s
        if (pageReady) js(s)
    }

    private fun js(uiJson: String) {
        webView?.evaluateJavascript("window.WithMi && WithMi.onMessage && WithMi.onMessage($uiJson)", null)
    }

    private fun handle(msg: JsonObject) {
        when (msg["type"]?.jsonPrimitive?.content) {
            "scan" -> scan.launch(ScanOptions()
                .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                .setPrompt("掃描電腦上 With Mi 的配對 QR")
                .setBeepEnabled(false)
                .setOrientationLocked(false))
            "unpair" -> {
                controller?.stop()
                controller = null
                uiCache.clear()
                store.clear()
                push(status("unpaired"))
            }
            "telemetry" -> msg["data"]?.let { controller?.sendTelemetry(it) }
            "cast" -> msg["data"]?.let { controller?.sendCast(it) }
            "widget_action" -> {
                val w = msg["widget"]?.jsonPrimitive?.contentOrNull ?: return
                val a = msg["action"]?.jsonPrimitive?.contentOrNull ?: return
                controller?.sendWidgetAction(w, a, msg["args"]?.takeIf { it !is JsonNull })
            }
        }
    }

    /** JS 在 WebView 的背景執行緒呼叫，轉回 main thread */
    private inner class Bridge {
        @JavascriptInterface
        fun postMessage(json: String) {
            val o = runCatching { Json.parseToJsonElement(json).jsonObject }.getOrNull() ?: return
            runOnUiThread { handle(o) }
        }
    }

    private companion object {
        const val TAG = "withmi"

        fun status(state: String, hint: String = "none", detail: String? = null): JsonObject {
            val m = mutableMapOf<String, JsonElement>("state" to JsonPrimitive(state), "hint" to JsonPrimitive(hint))
            detail?.let { m["detail"] = JsonPrimitive(it) }
            return JsonObject(m)
        }
    }
}

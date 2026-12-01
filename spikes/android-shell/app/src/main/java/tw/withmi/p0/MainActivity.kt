package tw.withmi.p0

/**
 * With Mi P0 / 0.4 — Android 最小殼
 *
 * 只做三件事：
 *   1. 用 WebViewAssetLoader 以 https://appassets.androidplatform.net 載入 shared-web
 *      → 讓頁面成為 secure context，RTCPeerConnection 才可用（D-06）
 *   2. 原生層開 WebSocket 連信令伺服器，與網頁之間用 JS bridge 轉送（D-09）
 *   3. 提供網頁拿不到的裝置狀態：電池溫度、電量、thermal status
 *
 * 刻意沒有任何 UI、設定畫面、錯誤復原 —— P0 只要量測數據。
 *
 * 啟動方式（信令位址由 adb 傳入，不寫死）：
 *   adb shell am start -n tw.withmi.p0/.MainActivity \
 *       -e ws ws://192.168.50.108:8080/ws
 */

import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.WindowManager
import android.webkit.ConsoleMessage
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.appcompat.app.AppCompatActivity
import androidx.webkit.WebViewAssetLoader

class MainActivity : AppCompatActivity() {

    companion object {
        const val TAG = "WithMiP0"
        // WebViewAssetLoader 的預設網域。用 https 才是 secure context。
        const val BASE = "https://appassets.androidplatform.net"
        const val DEFAULT_WS = "ws://192.168.50.108:8080/ws"
    }

    private lateinit var webView: WebView
    private lateinit var bridge: SignalBridge
    private lateinit var assetLoader: WebViewAssetLoader

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        // 量測期間螢幕不能關：WebView 在背景會被節流，fps 就不是真實數據
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

        val wsUrl = intent.getStringExtra("ws") ?: DEFAULT_WS
        Log.i(TAG, "啟動 wsUrl=$wsUrl")
        Log.i(TAG, "裝置 ${Build.MANUFACTURER} ${Build.MODEL} Android ${Build.VERSION.RELEASE} (SDK ${Build.VERSION.SDK_INT})")

        assetLoader = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()

        webView = WebView(this)
        setContentView(webView)

        // 讓 chrome://inspect 與 logcat 都能看到頁面內部狀況
        WebView.setWebContentsDebuggingEnabled(true)

        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            mediaPlaybackRequiresUserGesture = false  // 不設這個，<video> 在沒有手勢時不會自動播
            // 刻意**不設** mixedContentMode：
            // 它對 ws: 連線無效（見 D-09），設了只會造成「以為解決了」的錯覺。
        }

        webView.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(
                view: WebView, request: WebResourceRequest
            ): WebResourceResponse? = assetLoader.shouldInterceptRequest(request.url)

            override fun onPageFinished(view: WebView, url: String) {
                Log.i(TAG, "頁面載入完成 $url")
                // 頁面就緒後才告訴它 WebSocket 已經連上（避免 _opened() 比頁面還早）
                bridge.notifyPageReady()
            }
        }

        // 把網頁的 console 全部導到 logcat ——
        // 規格要求「Android 可另用 adb logcat 交叉驗證」，這是交叉驗證的來源。
        webView.webChromeClient = object : WebChromeClient() {
            override fun onConsoleMessage(cm: ConsoleMessage): Boolean {
                Log.i(TAG, "[web:${cm.messageLevel()}] ${cm.message()} (${cm.sourceId()}:${cm.lineNumber()})")
                return true
            }
        }

        bridge = SignalBridge(wsUrl, webView, DeviceStatus(this))
        // 名稱必須與 shared-web/bridge.js 偵測的 window.WithMiNative 一致
        webView.addJavascriptInterface(bridge, "WithMiNative")
        bridge.connect()

        webView.loadUrl("$BASE/assets/index.html")
    }

    override fun onDestroy() {
        bridge.close()
        webView.destroy()
        super.onDestroy()
    }
}

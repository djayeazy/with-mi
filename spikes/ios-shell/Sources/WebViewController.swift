import UIKit
import WebKit

/// 全螢幕 WKWebView，載入 App 內打包的 shared-web/index.html。
///
/// 為什麼用 loadFileURL 而不是自訂 scheme（D-06）：
///   file:// 在 WebKit 被視為 potentially trustworthy → secure context → 有 RTCPeerConnection；
///   自訂 scheme（WKURLSchemeHandler）預設不是 secure context。
///   實際是否成立以頁面 hello 回報的 isSecureContext / hasRTCPeerConnection 為準，不以推論結案。
final class WebViewController: UIViewController, WKNavigationDelegate {
    private let wsURL: URL
    private var webView: WKWebView!
    private var bridge: SignalBridge!
    private var statusTimer: Timer?

    init(wsURL: URL) {
        self.wsURL = wsURL
        super.init(nibName: nil, bundle: nil)
    }
    required init?(coder: NSCoder) { fatalError("不使用 storyboard") }

    override func loadView() {
        let config = WKWebViewConfiguration()
        // <video> 要能 inline 自動播放，否則 iPhone 會強制全螢幕播放器或等使用者點擊
        config.allowsInlineMediaPlayback = true
        config.mediaTypesRequiringUserActionForPlayback = []

        webView = WKWebView(frame: .zero, configuration: config)
        webView.navigationDelegate = self
        webView.scrollView.isScrollEnabled = false
        webView.backgroundColor = .black
        webView.isOpaque = false
        if #available(iOS 16.4, *) {
            // 允許用 Mac 的 Safari 網頁檢閱器除錯（只影響開發）
            webView.isInspectable = true
        }

        bridge = SignalBridge(wsURL: wsURL, webView: webView)
        // WKWebView 初始化時會複製 configuration，所以掛在 webView 實際使用的那份上
        webView.configuration.userContentController.add(bridge, name: "withmi")
        view = webView
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        guard let dir = Bundle.main.url(forResource: "shared-web", withExtension: nil) else {
            NSLog("[withmi] 找不到打包的 shared-web/ 目錄")
            return
        }
        let index = dir.appendingPathComponent("index.html")
        webView.loadFileURL(index, allowingReadAccessTo: dir)
    }

    override var prefersStatusBarHidden: Bool { true }
    override var prefersHomeIndicatorAutoHidden: Bool { true }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        NSLog("[withmi] 頁面載入完成 %@", webView.url?.absoluteString ?? "-")
        bridge.pageDidLoad()
        startDeviceStatus()
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        // 長時間播放時 WebContent 行程可能因記憶體被系統殺掉；記下來並重載，量測報告要算進中斷次數
        NSLog("[withmi] WebContent 行程終止，重新載入")
        bridge.sendNote("ios: WebContent process terminated, reloading")
        webView.reload()
    }

    /// WKWebView 沒有同步呼叫原生的管道（不像 Android 的 addJavascriptInterface），
    /// 所以改由原生每秒把狀態推進 window.WithMiNativeStatus，telemetry.js 取樣時讀它。
    private func startDeviceStatus() {
        statusTimer?.invalidate()
        statusTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
            guard let self else { return }
            let json = DeviceStatus.json()
            self.webView.evaluateJavaScript("window.WithMiNativeStatus=\(json);", completionHandler: nil)
        }
    }
}

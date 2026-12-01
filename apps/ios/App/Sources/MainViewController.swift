import UIKit
import WebKit
import WithMiKit

/// 全螢幕 WKWebView（packages/web）＋原生連線層。
///
/// 網頁 ↔ 原生：
///   原生 → 網頁：`WithMi.onStatus(status)`，status 見 ConnectionController.Status
///   網頁 → 原生：`webkit.messageHandlers.withmi.postMessage({type: ...})`
///     scan        開相機掃配對 QR
///     unpair      清除配對
///     telemetry   {data} 轉送 Agent（debug 面板）
///     widget_action {widget, action, args} 轉送 Agent（M2）
///   Agent 的 `ui` 訊息 → `WithMi.onMessage(data)`
///
/// 啟動參數 `-pairURI withmi://...` 可跳過相機直接配對（模擬器與自動化測試用）。
final class MainViewController: UIViewController, WKScriptMessageHandler, WKNavigationDelegate {
    private var webView: WKWebView!
    private var controller: ConnectionController?
    private var pageReady = false
    private var lastStatus: [String: Any] = ["state": "unpaired", "hint": "none"]
    /// 最近一次的 layout／scene／各 widget_data，網頁重新載入後重播
    private var uiCache: [String: String] = [:]

    // 看板固定橫向；Info.plist 另開直向是給掃 QR 畫面用
    override var supportedInterfaceOrientations: UIInterfaceOrientationMask { .landscape }

    override func loadView() {
        let cfg = WKWebViewConfiguration()
        cfg.userContentController.add(WeakHandler(self), name: "withmi")
        webView = WKWebView(frame: .zero, configuration: cfg)
        webView.navigationDelegate = self
        webView.isOpaque = false
        webView.backgroundColor = .black
        webView.scrollView.isScrollEnabled = false
        view = webView
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        if let index = Bundle.main.url(forResource: "index", withExtension: "html", subdirectory: "web") {
            webView.loadFileURL(index, allowingReadAccessTo: index.deletingLastPathComponent())
        }
        if let uri = UserDefaults.standard.string(forKey: "pairURI") {
            pair(with: uri)
        } else {
            startIfPaired()
        }
    }

    override var prefersStatusBarHidden: Bool { true }
    override var prefersHomeIndicatorAutoHidden: Bool { true }

    private func startIfPaired() {
        controller?.stop()
        controller = nil
        guard let (p, token) = PairingStore.load() else {
            push(["state": "unpaired", "hint": "none"])
            return
        }
        let c = ConnectionController(pairing: p, token: token)
        c.onStatus = { [weak self] s in
            guard let d = try? JSONEncoder().encode(s), let o = try? JSONSerialization.jsonObject(with: d) as? [String: Any] else { return }
            self?.push(o)
        }
        c.onNeedsPairing = { PairingStore.clear() }
        c.onUi = { [weak self] v in self?.pushUi(v) }
        c.onCast = { [weak self] v in self?.pushCast(v) }
        controller = c
        c.start()
    }

    private func pair(with uri: String) {
        push(["state": "pairing", "hint": "none"])
        Task {
            let r = await PairingFlow.pair(uri: uri)
            await MainActor.run {
                switch r {
                case .success: self.startIfPaired()
                case .failure(let f): self.push(["state": "unpaired", "hint": "pair_failed", "detail": "\(f)"])
                }
            }
        }
    }

    private func push(_ status: [String: Any]) {
        lastStatus = status
        guard pageReady, let d = try? JSONSerialization.data(withJSONObject: status), let s = String(data: d, encoding: .utf8) else { return }
        webView.evaluateJavaScript("window.WithMi && WithMi.onStatus(\(s))")
    }

    private func pushUi(_ v: JSONValue) {
        guard let d = try? JSONEncoder().encode(v), let s = String(data: d, encoding: .utf8) else { return }
        var key = "?"
        if case let .object(o) = v {
            if case let .string(t)? = o["type"] { key = t }
            if case let .string(w)? = o["widget"] { key += ":" + w }
        }
        uiCache[key] = s
        if pageReady { webView.evaluateJavaScript("window.WithMi && WithMi.onMessage && WithMi.onMessage(\(s))") }
    }

    /// 投射信令只給當下的頁面，不快取（網頁重新載入後會自己重新 start）
    private func pushCast(_ v: JSONValue) {
        guard pageReady, let d = try? JSONEncoder().encode(JSONValue.object(["type": .string("cast"), "data": v])),
              let s = String(data: d, encoding: .utf8) else { return }
        webView.evaluateJavaScript("window.WithMi && WithMi.onMessage && WithMi.onMessage(\(s))")
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        pageReady = true
        push(lastStatus)
        // layout 先送，場景與資料才有地方放
        for (_, s) in uiCache.sorted(by: { ($0.key == "layout" ? 0 : 1) < ($1.key == "layout" ? 0 : 1) }) {
            webView.evaluateJavaScript("window.WithMi && WithMi.onMessage && WithMi.onMessage(\(s))")
        }
    }

    func userContentController(_ ucc: WKUserContentController, didReceive message: WKScriptMessage) {
        guard let body = message.body as? [String: Any], let type = body["type"] as? String else { return }
        switch type {
        case "scan":
            let scanner = QRScannerViewController()
            scanner.modalPresentationStyle = .fullScreen
            scanner.onCode = { [weak self, weak scanner] code in
                scanner?.dismiss(animated: true)
                self?.pair(with: code)
            }
            present(scanner, animated: true)
        case "unpair":
            controller?.stop()
            controller = nil
            uiCache.removeAll()
            PairingStore.clear()
            push(["state": "unpaired", "hint": "none"])
        case "telemetry":
            if let data = body["data"], let d = try? JSONSerialization.data(withJSONObject: data),
               let v = try? JSONDecoder().decode(JSONValue.self, from: d) {
                controller?.sendTelemetry(v)
            }
        case "cast":
            if let data = body["data"], let d = try? JSONSerialization.data(withJSONObject: data),
               let v = try? JSONDecoder().decode(JSONValue.self, from: d) {
                controller?.sendCast(v)
            }
        case "widget_action":
            guard let widget = body["widget"] as? String, let action = body["action"] as? String else { return }
            var args: JSONValue?
            if let a = body["args"], let d = try? JSONSerialization.data(withJSONObject: a, options: .fragmentsAllowed) {
                args = try? JSONDecoder().decode(JSONValue.self, from: d)
            }
            controller?.sendWidgetAction(widget: widget, action: action, args: args)
        default:
            break
        }
    }
}

/// WKUserContentController 會強持有 handler，用弱參照避免循環
private final class WeakHandler: NSObject, WKScriptMessageHandler {
    weak var target: WKScriptMessageHandler?
    init(_ t: WKScriptMessageHandler) { target = t }
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        target?.userContentController(c, didReceive: m)
    }
}

import Foundation
import WebKit

/// SignalBridge — 網頁與信令伺服器之間的原生橋接（D-09 的 iOS 實作，對應 Android 的 SignalBridge.kt）
///
/// 流程：
///   網頁 → webkit.messageHandlers.withmi.postMessage(json) → URLSessionWebSocketTask → 伺服器
///   伺服器 → receive → evaluateJavaScript("WithMiBridge._deliver(json)") → 網頁
///
/// 第一次連線時 iOS 會跳「本機網路」權限，使用者按允許前連線會失敗，
/// 所以失敗後每 2 秒重連，不需要重開 App。
final class SignalBridge: NSObject, WKScriptMessageHandler, URLSessionWebSocketDelegate {
    private let wsURL: URL
    private weak var webView: WKWebView?
    private lazy var session = URLSession(configuration: .default, delegate: self, delegateQueue: .main)
    private var task: URLSessionWebSocketTask?
    private var wsOpen = false
    private var pageReady = false
    // 頁面還沒載完就收到的訊息、WebSocket 還沒連上就要送的訊息，都要留著
    private var pendingToPage: [String] = []
    private var pendingToServer: [String] = []

    init(wsURL: URL, webView: WKWebView) {
        self.wsURL = wsURL
        self.webView = webView
        super.init()
        connect()
    }

    // MARK: - WebSocket

    private func connect() {
        NSLog("[withmi] 連線 %@", wsURL.absoluteString)
        let t = session.webSocketTask(with: wsURL)
        task = t
        t.resume()
        receive(on: t)
    }

    private func scheduleReconnect() {
        wsOpen = false
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.connect() }
    }

    private func receive(on t: URLSessionWebSocketTask) {
        t.receive { [weak self] result in
            guard let self, t === self.task else { return }
            switch result {
            case .success(.string(let text)):
                self.toPage(text)
                self.receive(on: t)
            case .success(.data(let data)):
                self.toPage(String(decoding: data, as: UTF8.self))
                self.receive(on: t)
            case .success:
                self.receive(on: t)
            case .failure(let e):
                NSLog("[withmi] WebSocket 接收失敗：%@", e.localizedDescription)
                self.scheduleReconnect()
            }
        }
    }

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask,
                    didOpenWithProtocol protocol: String?) {
        guard webSocketTask === task else { return }
        NSLog("[withmi] WebSocket 已連線")
        wsOpen = true
        let queued = pendingToServer
        pendingToServer.removeAll()
        queued.forEach(toServer)
        if pageReady { webView?.evaluateJavaScript("WithMiBridge._opened()", completionHandler: nil) }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard task === self.task else { return }
        NSLog("[withmi] WebSocket 結束：%@", error?.localizedDescription ?? "正常關閉")
        scheduleReconnect()
    }

    private func toServer(_ text: String) {
        guard wsOpen, let t = task else {
            // 量測資料（遙測、條碼）斷線時直接丟掉：排隊等重連會在下一輪量測一次灌進數百筆過期樣本
            if text.contains("\"type\":\"telemetry\"") || text.contains("\"type\":\"barcode\"") { return }
            pendingToServer.append(text)
            return
        }
        t.send(.string(text)) { e in
            if let e { NSLog("[withmi] 送出失敗：%@", e.localizedDescription) }
        }
    }

    // MARK: - 網頁

    func pageDidLoad() {
        pageReady = true
        let queued = pendingToPage
        pendingToPage.removeAll()
        queued.forEach(toPage)
        if wsOpen { webView?.evaluateJavaScript("WithMiBridge._opened()", completionHandler: nil) }
    }

    private func toPage(_ text: String) {
        guard pageReady else { pendingToPage.append(text); return }
        // 以 JSON 字串字面值嵌入，避免訊息內容裡的引號或換行破壞 JS 語法
        guard let lit = try? JSONSerialization.data(withJSONObject: text, options: .fragmentsAllowed),
              let js = String(data: lit, encoding: .utf8) else { return }
        webView?.evaluateJavaScript("WithMiBridge._deliver(\(js))", completionHandler: nil)
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.name == "withmi", let text = message.body as? String else { return }
        toServer(text)
    }

    func sendNote(_ text: String) {
        guard let d = try? JSONSerialization.data(withJSONObject: ["type": "note", "text": text]) else { return }
        toServer(String(decoding: d, as: UTF8.self))
    }
}

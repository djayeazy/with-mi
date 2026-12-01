// With Mi P0 / 0.6 — 走 USB 的手機端中繼（T-20，只在 Debug 建置啟用）
//
// usbmuxd 只能由 Mac 向手機發起 TCP 連線，但 ICE-TCP 與信令 WebSocket 都是手機主動去連 Mac。
// 所以反過來做：
//   1. Mac 的 usb-ice-bridge.py 經 iproxy 先連上手機的上行埠（事先備好幾條）。
//   2. 手機端（WebKit 或 SignalBridge）連手機自己的本地埠，這裡把它和一條備好的上行配對、雙向轉送。
// 兩組各自配對，互不搶上行：
//   ice：WebKit 連 47910 ⇄ 上行 47911 → Mac str0m（ICE-TCP）
//   signal：SignalBridge 連 127.0.0.1:47920 ⇄ 上行 47921 → Mac 信令伺服器（H-14：Wi-Fi 關閉時信令也走 USB）
// 中繼只搬位元組，不解析內容。

#if DEBUG
import Foundation
import Network

final class UsbRelay {
    // ice 不限本機：candidate 宣告的是手機自己某個介面的 IP（WebKit 會丟掉 127.0.0.1）
    static let ice = UsbRelay(name: "ice", localPort: 47910, uplinkPort: 47911, loopbackOnly: false)
    static let signal = UsbRelay(name: "signal", localPort: 47920, uplinkPort: 47921, loopbackOnly: true)

    private let name: String
    private let localPort: NWEndpoint.Port
    private let uplinkPort: NWEndpoint.Port
    private let loopbackOnly: Bool
    private let queue: DispatchQueue
    private var listeners: [NWListener] = []
    private var idleUplinks: [NWConnection] = []
    private var waitingLocal: [NWConnection] = []

    private init(name: String, localPort: NWEndpoint.Port, uplinkPort: NWEndpoint.Port, loopbackOnly: Bool) {
        self.name = name
        self.localPort = localPort
        self.uplinkPort = uplinkPort
        self.loopbackOnly = loopbackOnly
        self.queue = DispatchQueue(label: "withmi.usbrelay.\(name)")
    }

    func start() {
        guard listeners.isEmpty else { return }
        listen(localPort, loopbackOnly: loopbackOnly) { [weak self] c in
            guard let self else { return }
            NSLog("[withmi] usbrelay[%@] 本地連入 %@", self.name, "\(c.endpoint)")
            self.waitingLocal.append(c)
            self.pair()
        }
        listen(uplinkPort, loopbackOnly: false) { [weak self] c in
            guard let self else { return }
            NSLog("[withmi] usbrelay[%@] 上行備妥 %@", self.name, "\(c.endpoint)")
            self.idleUplinks.append(c)
            self.pair()
        }
    }

    private func listen(_ port: NWEndpoint.Port, loopbackOnly: Bool, onConn: @escaping (NWConnection) -> Void) {
        let params = NWParameters.tcp
        if loopbackOnly {
            // 只收本機連線，不對 Wi-Fi 開放
            params.requiredLocalEndpoint = .hostPort(host: .ipv4(.loopback), port: port)
        }
        do {
            // requiredLocalEndpoint 已帶埠號時再傳 on: port 會 EINVAL
            let l = loopbackOnly ? try NWListener(using: params) : try NWListener(using: params, on: port)
            l.newConnectionHandler = { [weak self] c in
                guard let self else { return }
                c.start(queue: self.queue)
                onConn(c)
            }
            l.stateUpdateHandler = { [name] s in NSLog("[withmi] usbrelay[%@] listener %@ %@", name, "\(port)", "\(s)") }
            l.start(queue: queue)
            listeners.append(l)
        } catch {
            NSLog("[withmi] usbrelay[%@] listener %@ 建立失敗：%@", name, "\(port)", "\(error)")
        }
    }

    private func pair() {
        while !waitingLocal.isEmpty && !idleUplinks.isEmpty {
            let w = waitingLocal.removeFirst(), u = idleUplinks.removeFirst()
            NSLog("[withmi] usbrelay[%@] 配對 %@ ⇄ %@", name, "\(w.endpoint)", "\(u.endpoint)")
            pipe(from: w, to: u)
            pipe(from: u, to: w)
        }
    }

    private func pipe(from a: NWConnection, to b: NWConnection) {
        a.receive(minimumIncompleteLength: 1, maximumLength: 1 << 16) { [weak self] data, _, done, err in
            if let data, !data.isEmpty {
                b.send(content: data, completion: .contentProcessed { _ in })
            }
            if done || err != nil {
                a.cancel(); b.cancel()
                return
            }
            self?.pipe(from: a, to: b)
        }
    }
}
#endif

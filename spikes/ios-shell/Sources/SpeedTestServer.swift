// With Mi P0 / 0.6 — USB 隧道測速端點（T-19，只在 Debug 建置啟用）
//
// Mac 端用 iproxy 把本機埠經 usbmuxd 轉到手機的 47900，連上後先送 1 個位元組選方向：
//   'D'：下行（Mac → iPhone）。手機只收不存，每秒回一行 "<秒> <該秒位元組數>\n"；
//        Mac 關閉寫入端後，手機回 "END <總位元組> <經過毫秒>\n" 再關線。
//   'U'：上行（iPhone → Mac）。手機持續送 64 KiB 區塊，直到 Mac 關線。
//   'I'：列出手機的網路介面位址，每行 "<介面> <ipv4|ipv6> <位址>\n"，送完關線。
//        H-14 用來挑 ICE-TCP candidate 要宣告的 IP（Wi-Fi 關閉時沒有 en0 位址）。
// 吞吐量以「收的那一端」計算，避免把 socket 緩衝區算成已送達。

#if DEBUG
import Foundation
import Network

final class SpeedTestServer {
    static let shared = SpeedTestServer()
    static let port: NWEndpoint.Port = 47900

    private let queue = DispatchQueue(label: "withmi.speedtest")
    private var listener: NWListener?

    func start() {
        guard listener == nil else { return }
        do {
            let l = try NWListener(using: .tcp, on: Self.port)
            l.newConnectionHandler = { [weak self] c in self?.accept(c) }
            l.stateUpdateHandler = { s in NSLog("[withmi] speedtest listener %@", "\(s)") }
            l.start(queue: queue)
            listener = l
        } catch {
            NSLog("[withmi] speedtest listener 建立失敗：%@", "\(error)")
        }
    }

    private func accept(_ c: NWConnection) {
        c.start(queue: queue)
        c.receive(minimumIncompleteLength: 1, maximumLength: 1) { [weak self] data, _, _, _ in
            switch data?.first {
            case UInt8(ascii: "D"): self?.download(c)
            case UInt8(ascii: "U"): self?.upload(c, chunk: Data(count: 64 * 1024))
            case UInt8(ascii: "I"):
                c.send(content: Self.interfaceLines().data(using: .utf8),
                       completion: .contentProcessed { _ in c.cancel() })
            default: c.cancel()
            }
        }
    }

    // MARK: 下行：計數並每秒回報

    private func download(_ c: NWConnection) {
        let start = DispatchTime.now()
        var total = 0, bucket = 0, sec = 0
        let timer = DispatchSource.makeTimerSource(queue: queue)
        timer.schedule(deadline: .now() + 1, repeating: 1)
        timer.setEventHandler {
            sec += 1
            c.send(content: "\(sec) \(bucket)\n".data(using: .utf8), completion: .idempotent)
            bucket = 0
        }
        timer.resume()

        func loop() {
            c.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { data, _, done, err in
                if let n = data?.count { total += n; bucket += n }
                if done || err != nil {
                    timer.cancel()
                    let ms = (DispatchTime.now().uptimeNanoseconds - start.uptimeNanoseconds) / 1_000_000
                    c.send(content: "END \(total) \(ms)\n".data(using: .utf8),
                           completion: .contentProcessed { _ in c.cancel() })
                    return
                }
                loop()
            }
        }
        loop()
    }

    // MARK: 上行：一直送到對方關線

    private func upload(_ c: NWConnection, chunk: Data) {
        c.send(content: chunk, completion: .contentProcessed { [weak self] err in
            if err != nil { c.cancel(); return }
            self?.upload(c, chunk: chunk)
        })
    }

    // MARK: 介面位址

    private static func interfaceLines() -> String {
        var head: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&head) == 0, let first = head else { return "" }
        defer { freeifaddrs(head) }
        var out = ""
        for p in sequence(first: first, next: { $0.pointee.ifa_next }) {
            guard let sa = p.pointee.ifa_addr else { continue }
            let fam = Int32(sa.pointee.sa_family)
            guard fam == AF_INET || fam == AF_INET6 else { continue }
            var host = [CChar](repeating: 0, count: Int(NI_MAXHOST))
            let len = socklen_t(fam == AF_INET ? MemoryLayout<sockaddr_in>.size : MemoryLayout<sockaddr_in6>.size)
            guard getnameinfo(sa, len, &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST) == 0 else { continue }
            out += "\(String(cString: p.pointee.ifa_name)) \(fam == AF_INET ? "ipv4" : "ipv6") \(String(cString: host))\n"
        }
        return out
    }
}
#endif

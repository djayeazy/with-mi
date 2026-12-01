import Foundation
import Network

/// 用 mDNS（_withmi._tcp）找已配對的 Agent，回傳它目前的 IP。
/// 電腦換 IP（DHCP、換 Wi-Fi）時由重連狀態機觸發。
final class Discovery {
    private var browser: NWBrowser?
    private var resolving: [NWConnection] = []
    private var finished = false

    /// 在 timeout 內找 TXT `id` 等於 agentId 的服務；找到回傳 IP 陣列，找不到回傳空陣列。
    func find(agentId: String, timeout: TimeInterval = 3, completion: @escaping ([String]) -> Void) {
        cancel()
        finished = false
        let params = NWParameters()
        params.includePeerToPeer = false
        let b = NWBrowser(for: .bonjourWithTXTRecord(type: "_withmi._tcp", domain: nil), using: params)
        browser = b
        b.browseResultsChangedHandler = { [weak self] results, _ in
            for r in results {
                guard case let .bonjour(txt) = r.metadata, txt["id"] == agentId else { continue }
                self?.resolve(r.endpoint, completion: completion)
            }
        }
        b.start(queue: .main)
        DispatchQueue.main.asyncAfter(deadline: .now() + timeout) { [weak self] in
            self?.finish([], completion)
        }
    }

    /// Bonjour endpoint 沒有 IP；連一次 TCP 取 remoteEndpoint 再關掉。
    /// 限定 IPv4：Agent 只聽 0.0.0.0，而且 IPv6 link-local 去掉 scope 後也連不上
    private func resolve(_ endpoint: NWEndpoint, completion: @escaping ([String]) -> Void) {
        let params = NWParameters.tcp
        if let ip = params.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options { ip.version = .v4 }
        let c = NWConnection(to: endpoint, using: params)
        resolving.append(c)
        c.stateUpdateHandler = { [weak self, weak c] state in
            guard case .ready = state, let c else { return }
            if case let .hostPort(host, _)? = c.currentPath?.remoteEndpoint {
                var ip = "\(host)"
                if let pct = ip.firstIndex(of: "%") { ip = String(ip[..<pct]) } // 去掉 IPv6 scope
                self?.finish([ip], completion)
            }
            c.cancel()
        }
        c.start(queue: .main)
    }

    private func finish(_ hosts: [String], _ completion: ([String]) -> Void) {
        guard !finished else { return }
        finished = true
        cancel()
        completion(hosts)
    }

    func cancel() {
        browser?.cancel()
        browser = nil
        resolving.forEach { $0.cancel() }
        resolving.removeAll()
    }
}

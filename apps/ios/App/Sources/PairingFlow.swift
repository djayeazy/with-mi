import Foundation
import WithMiKit

/// 用 QR 內容配對：逐一嘗試 QR 裡的 IP，第一個成功的就用它。
enum PairingFlow {
    enum Failure: Error {
        case invalidQR(String)
        case rejected(String)
        case unreachable(String)
    }

    static func pair(uri text: String) async -> Result<Pairing, Failure> {
        let uri: PairingURI
        do { uri = try PairingURI(text) } catch { return .failure(.invalidQR("\(error)")) }
        var lastError = "QR 裡沒有可用的 IP"
        for host in uri.hosts {
            let c = AgentConnection(url: uri.url(host: host), fingerprint: uri.fingerprint, timeout: 4)
            defer { c.close() }
            do {
                let reply = try await c.handshake(.pairRequest(protocol: .client, client: ConnectionController.client, secret: uri.secret))
                guard case let .pairOk(_, agent, token) = reply else { return .failure(.rejected("非預期回覆")) }
                // 成功的 IP 放第一個，其餘留著備用
                let hosts = [host] + uri.hosts.filter { $0 != host }
                let p = Pairing(agentId: agent.agentId, agentName: agent.agentName, hosts: hosts, port: uri.port, fingerprint: uri.fingerprint)
                do { try PairingStore.save(p, token: token) } catch { return .failure(.rejected("\(error)")) }
                return .success(p)
            } catch let AgentConnection.ConnectError.rejected(_, message) {
                return .failure(.rejected(message))
            } catch {
                lastError = "\(host)：\(error)"
            }
        }
        return .failure(.unreachable(lastError))
    }
}

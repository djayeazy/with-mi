import Foundation

/// 配對 QR 的內容：`withmi://pair?v=1&id=..&n=..&h=ip1,ip2&p=..&fp=..&s=..&ttl=..`
/// 產生端在 apps/agent/core/src/discovery.rs。
public struct PairingURI: Equatable, Sendable {
    public var agentId: String
    public var agentName: String
    public var hosts: [String]
    public var port: UInt16
    /// 憑證 SHA-256（小寫 hex）
    public var fingerprint: String
    public var secret: String

    public enum ParseError: Error, Equatable {
        case notWithMi, unsupportedVersion(String), missing(String), invalid(String)
    }

    public init(_ text: String) throws {
        guard let u = URLComponents(string: text), u.scheme == "withmi", u.host == "pair" else { throw ParseError.notWithMi }
        var q: [String: String] = [:]
        for item in u.queryItems ?? [] { q[item.name] = item.value }
        func need(_ k: String) throws -> String {
            guard let v = q[k], !v.isEmpty else { throw ParseError.missing(k) }
            return v
        }
        let v = try need("v")
        guard v == "1" else { throw ParseError.unsupportedVersion(v) }
        agentId = try need("id")
        agentName = q["n"] ?? ""
        hosts = try need("h").split(separator: ",").map(String.init)
        guard let p = UInt16(try need("p")), p > 0 else { throw ParseError.invalid("p") }
        port = p
        fingerprint = try need("fp").lowercased()
        guard fingerprint.count == 64, fingerprint.allSatisfy(\.isHexDigit) else { throw ParseError.invalid("fp") }
        secret = try need("s")
    }

    public func url(host: String) -> URL {
        URL(string: "wss://\(host):\(port)/ws")!
    }
}

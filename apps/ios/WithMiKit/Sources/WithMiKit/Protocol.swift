import Foundation

// With Mi 訊息協定 v1 的 Swift 版。權威定義在 packages/protocol/src/lib.rs，
// 測試會讀同一組 packages/protocol/fixtures/*.json 確認兩邊一致。

public struct VersionRange: Codable, Equatable, Sendable {
    public var min: UInt32
    public var max: UInt32
    public init(min: UInt32, max: UInt32) { self.min = min; self.max = max }
    public static let client = VersionRange(min: 1, max: 1)
}

public enum Platform: String, Codable, Sendable {
    case ios, android, macos, windows, test
}

public struct ClientInfo: Codable, Equatable, Sendable {
    public var platform: Platform
    public var appVersion: String
    public var deviceId: String
    public var deviceName: String
    public init(platform: Platform, appVersion: String, deviceId: String, deviceName: String) {
        self.platform = platform; self.appVersion = appVersion; self.deviceId = deviceId; self.deviceName = deviceName
    }
    enum CodingKeys: String, CodingKey {
        case platform, appVersion = "app_version", deviceId = "device_id", deviceName = "device_name"
    }
}

public struct AgentInfo: Codable, Equatable, Sendable {
    public var agentId: String
    public var agentName: String
    public var agentVersion: String
    enum CodingKeys: String, CodingKey {
        case agentId = "agent_id", agentName = "agent_name", agentVersion = "agent_version"
    }
}

public enum ErrorCode: String, Codable, Sendable {
    case badRequest = "bad_request"
    case unsupportedVersion = "unsupported_version"
    case unauthorized
    case pairingRejected = "pairing_rejected"
    case `internal`
}

/// 任意 JSON（遙測內容）
public enum JSONValue: Codable, Equatable, Sendable {
    case null, bool(Bool), number(Double), string(String), array([JSONValue]), object([String: JSONValue])

    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let b = try? c.decode(Bool.self) { self = .bool(b) }
        else if let n = try? c.decode(Double.self) { self = .number(n) }
        else if let s = try? c.decode(String.self) { self = .string(s) }
        else if let a = try? c.decode([JSONValue].self) { self = .array(a) }
        else { self = .object(try c.decode([String: JSONValue].self)) }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .bool(let b): try c.encode(b)
        case .number(let n): try c.encode(n)
        case .string(let s): try c.encode(s)
        case .array(let a): try c.encode(a)
        case .object(let o): try c.encode(o)
        }
    }
}

public enum Message: Equatable, Sendable {
    case hello(protocol: VersionRange, client: ClientInfo, token: String, caps: [String])
    case helloAck(protocol: UInt32, agent: AgentInfo, caps: [String], sessionId: String, heartbeatMs: UInt64)
    case pairRequest(protocol: VersionRange, client: ClientInfo, secret: String)
    case pairOk(protocol: UInt32, agent: AgentInfo, token: String)
    case ping(t: UInt64)
    case pong(t: UInt64, peerT: UInt64)
    case telemetry(data: JSONValue)
    /// Agent → 手機：畫面資料（M2），原樣交給網頁
    case ui(data: JSONValue)
    /// 雙向：視窗投射的 WebRTC 信令（M3），原樣轉送
    case cast(data: JSONValue)
    /// 手機 → Agent：Widget 操作
    case widgetAction(widget: String, action: String, args: JSONValue?)
    case error(code: ErrorCode, message: String, supported: VersionRange?)
}

extension Message: Codable {
    enum Keys: String, CodingKey {
        case type, `protocol`, client, token, caps, agent, secret, t, data, code, message, supported, widget, action, args
        case sessionId = "session_id", heartbeatMs = "heartbeat_ms", peerT = "peer_t"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "hello":
            self = .hello(protocol: try c.decode(VersionRange.self, forKey: .protocol),
                          client: try c.decode(ClientInfo.self, forKey: .client),
                          token: try c.decode(String.self, forKey: .token),
                          caps: try c.decodeIfPresent([String].self, forKey: .caps) ?? [])
        case "hello_ack":
            self = .helloAck(protocol: try c.decode(UInt32.self, forKey: .protocol),
                             agent: try c.decode(AgentInfo.self, forKey: .agent),
                             caps: try c.decodeIfPresent([String].self, forKey: .caps) ?? [],
                             sessionId: try c.decode(String.self, forKey: .sessionId),
                             heartbeatMs: try c.decode(UInt64.self, forKey: .heartbeatMs))
        case "pair_request":
            self = .pairRequest(protocol: try c.decode(VersionRange.self, forKey: .protocol),
                                client: try c.decode(ClientInfo.self, forKey: .client),
                                secret: try c.decode(String.self, forKey: .secret))
        case "pair_ok":
            self = .pairOk(protocol: try c.decode(UInt32.self, forKey: .protocol),
                           agent: try c.decode(AgentInfo.self, forKey: .agent),
                           token: try c.decode(String.self, forKey: .token))
        case "ping":
            self = .ping(t: try c.decode(UInt64.self, forKey: .t))
        case "pong":
            self = .pong(t: try c.decode(UInt64.self, forKey: .t), peerT: try c.decode(UInt64.self, forKey: .peerT))
        case "telemetry":
            self = .telemetry(data: try c.decode(JSONValue.self, forKey: .data))
        case "ui":
            self = .ui(data: try c.decode(JSONValue.self, forKey: .data))
        case "cast":
            self = .cast(data: try c.decode(JSONValue.self, forKey: .data))
        case "widget_action":
            let args = try c.decodeIfPresent(JSONValue.self, forKey: .args)
            self = .widgetAction(widget: try c.decode(String.self, forKey: .widget),
                                 action: try c.decode(String.self, forKey: .action),
                                 args: args == .null ? nil : args)
        case "error":
            self = .error(code: try c.decode(ErrorCode.self, forKey: .code),
                          message: try c.decode(String.self, forKey: .message),
                          supported: try c.decodeIfPresent(VersionRange.self, forKey: .supported))
        default:
            throw DecodingError.dataCorruptedError(forKey: .type, in: c, debugDescription: "未知的訊息種類：\(type)")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case let .hello(p, client, token, caps):
            try c.encode("hello", forKey: .type); try c.encode(p, forKey: .protocol)
            try c.encode(client, forKey: .client); try c.encode(token, forKey: .token); try c.encode(caps, forKey: .caps)
        case let .helloAck(p, agent, caps, sid, hb):
            try c.encode("hello_ack", forKey: .type); try c.encode(p, forKey: .protocol)
            try c.encode(agent, forKey: .agent); try c.encode(caps, forKey: .caps)
            try c.encode(sid, forKey: .sessionId); try c.encode(hb, forKey: .heartbeatMs)
        case let .pairRequest(p, client, secret):
            try c.encode("pair_request", forKey: .type); try c.encode(p, forKey: .protocol)
            try c.encode(client, forKey: .client); try c.encode(secret, forKey: .secret)
        case let .pairOk(p, agent, token):
            try c.encode("pair_ok", forKey: .type); try c.encode(p, forKey: .protocol)
            try c.encode(agent, forKey: .agent); try c.encode(token, forKey: .token)
        case let .ping(t):
            try c.encode("ping", forKey: .type); try c.encode(t, forKey: .t)
        case let .pong(t, peerT):
            try c.encode("pong", forKey: .type); try c.encode(t, forKey: .t); try c.encode(peerT, forKey: .peerT)
        case let .telemetry(data):
            try c.encode("telemetry", forKey: .type); try c.encode(data, forKey: .data)
        case let .ui(data):
            try c.encode("ui", forKey: .type); try c.encode(data, forKey: .data)
        case let .cast(data):
            try c.encode("cast", forKey: .type); try c.encode(data, forKey: .data)
        case let .widgetAction(widget, action, args):
            try c.encode("widget_action", forKey: .type); try c.encode(widget, forKey: .widget)
            try c.encode(action, forKey: .action); try c.encodeIfPresent(args, forKey: .args)
        case let .error(code, message, supported):
            try c.encode("error", forKey: .type); try c.encode(code, forKey: .code)
            try c.encode(message, forKey: .message); try c.encodeIfPresent(supported, forKey: .supported)
        }
    }

    public func json() -> String {
        String(decoding: try! JSONEncoder().encode(self), as: UTF8.self)
    }

    public static func parse(_ text: String) throws -> Message {
        try JSONDecoder().decode(Message.self, from: Data(text.utf8))
    }
}

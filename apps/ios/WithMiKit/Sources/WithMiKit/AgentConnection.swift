import Foundation

/// 一條到 Agent 的 WebSocket 連線（wss + 指紋 pinning）。
/// 只負責「連上、交握、收發」；何時重連由 ReconnectMachine 決定。
public final class AgentConnection: @unchecked Sendable {
    public enum ConnectError: Error, Equatable {
        case failed(ReconnectMachine.FailureKind, String)
        case rejected(ErrorCode, String)
        case unexpected(String)
    }

    private let session: URLSession
    private let task: URLSessionWebSocketTask

    public init(url: URL, fingerprint: String, timeout: TimeInterval = 5) {
        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = timeout
        cfg.waitsForConnectivity = false
        session = URLSession(configuration: cfg, delegate: PinnedSessionDelegate(fingerprint: fingerprint), delegateQueue: nil)
        task = session.webSocketTask(with: url)
        task.resume()
    }

    deinit { session.invalidateAndCancel() }

    public func send(_ m: Message) async throws {
        try await task.send(.string(m.json()))
    }

    public func receive() async throws -> Message {
        switch try await task.receive() {
        case .string(let s): return try Message.parse(s)
        case .data(let d): return try Message.parse(String(decoding: d, as: UTF8.self))
        @unknown default: throw ConnectError.unexpected("未知的 WebSocket 訊息")
        }
    }

    public func close() {
        task.cancel(with: .normalClosure, reason: nil)
    }

    /// 送出交握訊息並等第一則回覆；錯誤一律轉成 ConnectError，讓狀態機分類。
    public func handshake(_ first: Message) async throws -> Message {
        do {
            try await send(first)
            let reply = try await receive()
            if case let .error(code, message, _) = reply { throw ConnectError.rejected(code, message) }
            return reply
        } catch let e as ConnectError {
            throw e
        } catch {
            throw ConnectError.failed(Self.classify(error), error.localizedDescription)
        }
    }

    static func classify(_ error: Error) -> ReconnectMachine.FailureKind {
        let ns = error as NSError
        guard ns.domain == NSURLErrorDomain else {
            // 連線被拒在 POSIX 層（ECONNREFUSED = 61）
            if ns.domain == NSPOSIXErrorDomain && ns.code == 61 { return .refused }
            return .other
        }
        switch ns.code {
        case NSURLErrorTimedOut: return .timeout
        case NSURLErrorCannotConnectToHost: return .refused
        case NSURLErrorCancelled, NSURLErrorServerCertificateUntrusted, NSURLErrorSecureConnectionFailed:
            // pinning 失敗時 challenge 被取消，URLSession 回報 cancelled
            return .pinMismatch
        default: return .other
        }
    }
}

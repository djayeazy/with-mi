import Foundation
import XCTest
@testable import WithMiKit

/// 真的啟動 Rust 版 Agent（withmi-agentd），用 Swift 的 pinning 與協定實作去配對、交握。
/// 需要先 `cargo build -p withmi-agent-core --bin withmi-agentd`；找不到執行檔時跳過。
final class AgentIntegrationTests: XCTestCase {
    static let repo = ProtocolTests.fixtures.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    static let agentd = repo.appendingPathComponent("target/debug/withmi-agentd")

    var process: Process?
    var pairURI: PairingURI!
    var fingerprint: String!
    let port = UInt16.random(in: 48000..<49000)

    override func setUpWithError() throws {
        try XCTSkipUnless(FileManager.default.isExecutableFile(atPath: Self.agentd.path), "沒有 withmi-agentd，先 cargo build")
        let data = FileManager.default.temporaryDirectory.appendingPathComponent("withmi-it-\(UUID().uuidString)")
        let p = Process()
        p.executableURL = Self.agentd
        p.arguments = ["--data", data.path, "--port", String(port), "--pair"]
        let pipe = Pipe()
        p.standardOutput = pipe
        p.standardError = FileHandle.nullDevice
        try p.run()
        process = p
        // 讀到 WITHMI_PAIR_URI 為止
        var buffer = ""
        let deadline = Date().addingTimeInterval(10)
        while Date() < deadline, !buffer.contains("WITHMI_PAIR_URI") {
            buffer += String(decoding: pipe.fileHandleForReading.availableData, as: UTF8.self)
        }
        let line = try XCTUnwrap(buffer.split(separator: "\n").first { $0.hasPrefix("WITHMI_PAIR_URI ") })
        pairURI = try PairingURI(String(line.dropFirst("WITHMI_PAIR_URI ".count)))
        fingerprint = pairURI.fingerprint
    }

    override func tearDown() {
        process?.terminate()
        process?.waitUntilExit()
    }

    var client: ClientInfo { ClientInfo(platform: .test, appVersion: "it", deviceId: "SWIFT-IT", deviceName: "Swift 測試") }
    var url: URL { URL(string: "wss://127.0.0.1:\(port)/ws")! }

    func test_配對後交握與心跳() async throws {
        let c1 = AgentConnection(url: url, fingerprint: fingerprint)
        let ok = try await c1.handshake(.pairRequest(protocol: .client, client: client, secret: pairURI.secret))
        guard case let .pairOk(_, agent, token) = ok else { return XCTFail("\(ok)") }
        XCTAssertEqual(agent.agentId, pairURI.agentId)
        c1.close()

        let c2 = AgentConnection(url: url, fingerprint: fingerprint)
        let ack = try await c2.handshake(.hello(protocol: .client, client: client, token: token, caps: []))
        guard case let .helloAck(p, _, _, _, hb) = ack else { return XCTFail("\(ack)") }
        XCTAssertEqual(p, 1)
        XCTAssertEqual(hb, 5000)
        try await c2.send(.ping(t: 7))
        guard case let .pong(t, _) = try await c2.receive() else { return XCTFail("沒有 pong") }
        XCTAssertEqual(t, 7)
        c2.close()
    }

    func test_指紋不符在TLS階段被拒() async {
        let wrong = String(fingerprint.reversed())
        let c = AgentConnection(url: url, fingerprint: wrong)
        do {
            _ = try await c.handshake(.pairRequest(protocol: .client, client: client, secret: pairURI.secret))
            XCTFail("指紋不符卻連上了")
        } catch let AgentConnection.ConnectError.failed(kind, _) {
            XCTAssertEqual(kind, .pinMismatch)
        } catch {
            XCTFail("\(error)")
        }
    }

    func test_錯誤token被拒() async {
        let c = AgentConnection(url: url, fingerprint: fingerprint)
        do {
            _ = try await c.handshake(.hello(protocol: .client, client: client, token: "wrong", caps: []))
            XCTFail("錯誤 token 卻通過")
        } catch let AgentConnection.ConnectError.rejected(code, _) {
            XCTAssertEqual(code, .unauthorized)
        } catch {
            XCTFail("\(error)")
        }
    }

    func test_Agent沒在跑_分類為被拒() async {
        let c = AgentConnection(url: URL(string: "wss://127.0.0.1:1/ws")!, fingerprint: fingerprint)
        do {
            _ = try await c.handshake(.ping(t: 1))
            XCTFail()
        } catch let AgentConnection.ConnectError.failed(kind, _) {
            XCTAssertEqual(kind, .refused)
        } catch {
            XCTFail("\(error)")
        }
    }
}

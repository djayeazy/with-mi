import Foundation
import XCTest
@testable import WithMiKit

final class ProtocolTests: XCTestCase {
    /// packages/protocol/fixtures：與 Rust 共用的相容性基準
    static let fixtures: URL = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("packages/protocol/fixtures")

    func test_fixtures_來回轉換語意不變() throws {
        let files = try FileManager.default.contentsOfDirectory(at: Self.fixtures, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "json" }
        XCTAssertGreaterThanOrEqual(files.count, 8)
        for f in files {
            let text = try String(contentsOf: f, encoding: .utf8)
            let msg = try Message.parse(text)
            let a = try JSONSerialization.jsonObject(with: Data(text.utf8)) as! NSDictionary
            let b = try JSONSerialization.jsonObject(with: Data(msg.json().utf8)) as! NSDictionary
            XCTAssertEqual(a, b, f.lastPathComponent)
        }
    }

    func test_未知種類解析失敗() {
        XCTAssertThrowsError(try Message.parse(#"{"type":"nope"}"#))
    }

    func test_配對URI_解析Rust產生的內容() throws {
        // 與 apps/agent/core/src/discovery.rs 的測試同一組輸入
        let fp = String(repeating: "ab", count: 32)
        let u = try PairingURI("withmi://pair?v=1&id=A1&n=Wei%20%E7%9A%84%20Mac&h=192.168.50.108%2C10.0.0.2&p=47800&fp=\(fp)&s=Xy3&ttl=120")
        XCTAssertEqual(u.agentName, "Wei 的 Mac")
        XCTAssertEqual(u.hosts, ["192.168.50.108", "10.0.0.2"])
        XCTAssertEqual(u.port, 47800)
        XCTAssertEqual(u.secret, "Xy3")
        XCTAssertEqual(u.url(host: "10.0.0.2").absoluteString, "wss://10.0.0.2:47800/ws")
    }

    func test_配對URI_錯誤內容被拒() {
        XCTAssertThrowsError(try PairingURI("https://example.com"))
        XCTAssertThrowsError(try PairingURI("withmi://pair?v=2&id=A&h=1.2.3.4&p=1&fp=\(String(repeating: "a", count: 64))&s=x"))
        XCTAssertThrowsError(try PairingURI("withmi://pair?v=1&id=A&h=1.2.3.4&p=1&fp=short&s=x"))
    }
}

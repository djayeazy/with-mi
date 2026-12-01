import XCTest
@testable import WithMiKit

final class ReconnectMachineTests: XCTestCase {
    typealias M = ReconnectMachine

    func machine(_ hosts: [String] = ["10.0.0.2"]) -> M {
        M(hosts: hosts, random: { 0.5 }) // jitter 歸零，數字好驗
    }

    func test_退避加倍且有上限() {
        let p = M.Policy()
        XCTAssertEqual(M.delay(attempt: 1, policy: p, random: 0.5), 0.5, accuracy: 1e-9)
        XCTAssertEqual(M.delay(attempt: 2, policy: p, random: 0.5), 1, accuracy: 1e-9)
        XCTAssertEqual(M.delay(attempt: 4, policy: p, random: 0.5), 4, accuracy: 1e-9)
        XCTAssertEqual(M.delay(attempt: 10, policy: p, random: 0.5), 5, accuracy: 1e-9)
        // jitter ±20%
        XCTAssertEqual(M.delay(attempt: 10, policy: p, random: 0), 4, accuracy: 1e-9)
        XCTAssertEqual(M.delay(attempt: 10, policy: p, random: 0.999999), 6, accuracy: 1e-4)
    }

    func test_連線成功後心跳() {
        var m = machine()
        XCTAssertEqual(m.handle(.start, now: 0), [.connect(host: "10.0.0.2")])
        XCTAssertEqual(m.handle(.connectSucceeded(sessionId: "s"), now: 0.1), [])
        XCTAssertEqual(m.handle(.heartbeatTick, now: 5), [.sendPing])
        _ = m.handle(.pongReceived, now: 5.02)
        XCTAssertEqual(m.handle(.heartbeatTick, now: 10), [.sendPing])
    }

    func test_收不到pong視為斷線並立刻重連() {
        var m = machine()
        _ = m.handle(.start, now: 0)
        _ = m.handle(.connectSucceeded(sessionId: "s"), now: 0)
        _ = m.handle(.heartbeatTick, now: 5)
        XCTAssertEqual(m.handle(.heartbeatTick, now: 10.5), [.close, .connect(host: "10.0.0.2")])
    }

    func test_多個IP逐一嘗試_兩輪失敗後改用mDNS() {
        var m = machine(["a", "b"])
        XCTAssertEqual(m.handle(.start, now: 0), [.connect(host: "a")])
        XCTAssertEqual(m.handle(.connectFailed(.timeout), now: 1), [.connect(host: "b")])
        XCTAssertEqual(m.handle(.connectFailed(.timeout), now: 2), [.schedule(after: 0.5)])
        XCTAssertEqual(m.handle(.timerFired, now: 2.5), [.connect(host: "a")])
        _ = m.handle(.connectFailed(.timeout), now: 3)
        XCTAssertEqual(m.handle(.connectFailed(.timeout), now: 4), [.startDiscovery])
        // 電腦換了 IP：mDNS 找到 c，放最前面立刻連
        XCTAssertEqual(m.handle(.discovered(hosts: ["c"]), now: 4.5), [.connect(host: "c")])
        XCTAssertEqual(m.hosts, ["c", "a", "b"])
    }

    func test_連續逾時且mDNS找不到_提示AP隔離() {
        var m = machine(["a"])
        _ = m.handle(.start, now: 0)
        _ = m.handle(.connectFailed(.timeout), now: 1)
        _ = m.handle(.timerFired, now: 1.5)
        _ = m.handle(.connectFailed(.timeout), now: 2)
        _ = m.handle(.discoveryFailed, now: 2)
        // 第三次逾時
        XCTAssertEqual(m.hint, .unreachable(suspectIsolation: false))
        _ = m.handle(.timerFired, now: 10)
        _ = m.handle(.connectFailed(.timeout), now: 11)
        _ = m.handle(.timerFired, now: 20)
        let e = m.handle(.connectFailed(.timeout), now: 21)
        XCTAssertEqual(e, [.startDiscovery])
        XCTAssertEqual(m.handle(.discoveryFailed, now: 22).first, .hint(.unreachable(suspectIsolation: true)))
    }

    func test_被拒絕連線不算AP隔離() {
        var m = machine(["a"])
        _ = m.handle(.start, now: 0)
        for t in stride(from: 1.0, through: 40, by: 1) {
            switch m.state {
            case .connecting: _ = m.handle(.connectFailed(.refused), now: t)
            case .waiting: _ = m.handle(.timerFired, now: t + 100)
            case .discovering: _ = m.handle(.discoveryFailed, now: t)
            default: break
            }
        }
        XCTAssertEqual(m.hint, .unreachable(suspectIsolation: false))
    }

    func test_token無效_停止重試回到配對() {
        var m = machine()
        _ = m.handle(.start, now: 0)
        XCTAssertEqual(m.handle(.rejected(.unauthorized), now: 1), [.close, .hint(.needsPairing)])
        XCTAssertEqual(m.state, .stopped)
        XCTAssertEqual(m.handle(.networkChanged(available: true), now: 2), [])
    }

    func test_版本不合_提示更新() {
        var m = machine()
        _ = m.handle(.start, now: 0)
        XCTAssertEqual(m.handle(.rejected(.unsupportedVersion), now: 1), [.close, .hint(.needsUpdate)])
    }

    func test_斷網時不嘗試_網路恢復立刻連() {
        var m = machine()
        _ = m.handle(.start, now: 0)
        _ = m.handle(.connectSucceeded(sessionId: "s"), now: 0)
        XCTAssertEqual(m.handle(.networkChanged(available: false), now: 1), [.close, .hint(.noNetwork)])
        XCTAssertEqual(m.state, .offline)
        XCTAssertEqual(m.handle(.networkChanged(available: true), now: 31), [.connect(host: "10.0.0.2")])
    }

    /// M1 門檻：手機斷 Wi-Fi 30 秒後恢復，10 秒內重連。
    /// 最壞情況：沒收到網路變化通知（例如 iOS 沒發 path 更新），只靠退避計時器。
    /// 以最慢的 jitter（+20%）模擬，Wi-Fi 在 t=30 恢復後要在 t=40 前連上。
    func test_斷網30秒_只靠退避也在10秒內重連() {
        var m = M(hosts: ["a", "b"], random: { 0.999999 })
        var t = 0.0
        _ = m.handle(.start, now: t)
        _ = m.handle(.connectSucceeded(sessionId: "s"), now: t)
        t = 1
        var effects = m.handle(.disconnected, now: t)
        let wifiBack = 31.0
        var reconnectedAt: Double?
        var guardCount = 0
        while reconnectedAt == nil && guardCount < 1000 {
            guardCount += 1
            for e in effects {
                switch e {
                case .connect:
                    t += 0.2 // 連線嘗試耗時
                    effects = t >= wifiBack
                        ? m.handle(.connectSucceeded(sessionId: "s2"), now: t)
                        : m.handle(.connectFailed(.timeout), now: t)
                    if t >= wifiBack { reconnectedAt = t }
                case .schedule(let after):
                    t += after
                    effects = m.handle(.timerFired, now: t)
                case .startDiscovery:
                    t += 2 // mDNS 瀏覽 2 秒
                    effects = t >= wifiBack ? m.handle(.discovered(hosts: ["a"]), now: t) : m.handle(.discoveryFailed, now: t)
                default:
                    continue
                }
                break
            }
        }
        let r = try! XCTUnwrap(reconnectedAt)
        XCTAssertLessThanOrEqual(r - wifiBack, 10, "Wi-Fi 恢復後 \(r - wifiBack) 秒才重連")
    }

    /// M1 門檻：Agent 重啟後 10 秒內重連（Agent 停 3 秒，期間連線被拒）
    func test_Agent重啟3秒_快速重連() {
        var m = machine()
        _ = m.handle(.start, now: 0)
        _ = m.handle(.connectSucceeded(sessionId: "s"), now: 0)
        var t = 10.0
        let agentBack = 13.0
        var effects = m.handle(.disconnected, now: t)
        var done: Double?
        for _ in 0..<100 where done == nil {
            guard let e = effects.first else { break }
            switch e {
            case .connect:
                t += 0.05
                if t >= agentBack { done = t; break }
                effects = m.handle(.connectFailed(.refused), now: t)
            case .schedule(let after):
                t += after
                effects = m.handle(.timerFired, now: t)
            case .startDiscovery:
                t += 2
                effects = m.handle(.discovered(hosts: ["10.0.0.2"]), now: t)
            default:
                effects.removeFirst()
            }
        }
        XCTAssertLessThan(try! XCTUnwrap(done) - agentBack, 7)
    }
}

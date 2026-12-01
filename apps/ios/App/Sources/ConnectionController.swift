import Foundation
import Network
import UIKit
import WithMiKit

/// 把 ReconnectMachine 的 Effect 變成真的動作：連線、計時、心跳、mDNS、網路監看。
/// 全部在 main queue 上執行，狀態機不需要鎖。
final class ConnectionController {
    struct Status: Encodable {
        var state: String
        var hint: String
        var host: String?
        var agentName: String?
        var sessionId: String?
        var rttMs: Double?
        var connects: Int
    }

    var onStatus: ((Status) -> Void)?
    var onNeedsPairing: (() -> Void)?
    /// Agent 送來的畫面資料（M2），原樣交給網頁
    var onUi: ((JSONValue) -> Void)?
    /// Agent 送來的投射信令（M3），原樣交給網頁，不快取
    var onCast: ((JSONValue) -> Void)?

    private var machine: ReconnectMachine
    private let pairing: Pairing
    private let token: String
    private var connection: AgentConnection?
    private var timer: DispatchWorkItem?
    private var heartbeat: Timer?
    private let discovery = Discovery()
    private let monitor = NWPathMonitor()
    private var status: Status
    private var generation = 0 // 舊連線的回呼一律丟掉
    // M1「斷 Wi-Fi 重連」量測：Wi-Fi 斷開／恢復的時刻（systemUptime），重連成功後以遙測回報
    private var wifiUp: Bool?
    private var wifiDownAt: TimeInterval?
    private var wifiRestoredAt: TimeInterval?

    init(pairing: Pairing, token: String) {
        self.pairing = pairing
        self.token = token
        machine = ReconnectMachine(hosts: pairing.hosts)
        status = Status(state: "idle", hint: "none", host: nil, agentName: pairing.agentName, sessionId: nil, rttMs: nil, connects: 0)
    }

    static var client: ClientInfo {
        let v = Bundle.main.infoDictionary
        let version = "\(v?["CFBundleShortVersionString"] ?? "?") (\(v?["CFBundleVersion"] ?? "?"))"
        return ClientInfo(platform: .ios, appVersion: version, deviceId: PairingStore.deviceId, deviceName: UIDevice.current.name)
    }

    func start() {
        monitor.pathUpdateHandler = { [weak self] path in
            let wifi = path.status == .satisfied && path.availableInterfaces.contains { $0.type == .wifi }
            DispatchQueue.main.async {
                self?.trackWifi(wifi)
                self?.feed(.networkChanged(available: path.status == .satisfied))
            }
        }
        monitor.start(queue: .global(qos: .utility))
        feed(.start)
    }

    func stop() {
        monitor.cancel()
        heartbeat?.invalidate()
        timer?.cancel()
        discovery.cancel()
        connection?.close()
    }

    /// Widget 操作（媒體控制等）送到 Agent
    func sendWidgetAction(widget: String, action: String, args: JSONValue?) {
        guard let c = connection, case .connected = machine.state else { return }
        Task { try? await c.send(.widgetAction(widget: widget, action: action, args: args)) }
    }

    /// 投射信令（M3）送到 Agent
    func sendCast(_ data: JSONValue) {
        guard let c = connection, case .connected = machine.state else { return }
        Task { try? await c.send(.cast(data: data)) }
    }

    /// 遙測（debug 面板 1.8）送到 Agent
    func sendTelemetry(_ data: JSONValue) {
        guard let c = connection, case .connected = machine.state else { return }
        Task { try? await c.send(.telemetry(data: data)) }
    }

    private var now: TimeInterval { ProcessInfo.processInfo.systemUptime }

    /// 只看 Wi-Fi：關 Wi-Fi 但有行動網路時 path 仍是 satisfied，不能用來量測
    private func trackWifi(_ up: Bool) {
        defer { wifiUp = up }
        guard let was = wifiUp, was != up else { return }
        if up { wifiRestoredAt = now } else { wifiDownAt = now; wifiRestoredAt = nil }
    }

    /// 重連成功後回報這次 Wi-Fi 中斷的時間（agent 端寫進事件 log，scripts/p1/wifi-reconnect-test.sh 分析）
    private func reportWifiReconnect() {
        guard let restored = wifiRestoredAt else { return }
        var d: [String: JSONValue] = ["kind": .string("wifi_reconnect"),
                                      "restore_to_connected_ms": .number(((now - restored) * 1000).rounded())]
        if let down = wifiDownAt { d["wifi_off_ms"] = .number(((restored - down) * 1000).rounded()) }
        wifiDownAt = nil
        wifiRestoredAt = nil
        sendTelemetry(.object(d))
    }

    private func feed(_ input: ReconnectMachine.Input) {
        let effects = machine.handle(input, now: now)
        effects.forEach(run)
        publish()
    }

    private func run(_ e: ReconnectMachine.Effect) {
        switch e {
        case .connect(let host): connect(host)
        case .close:
            generation += 1
            connection?.close()
            connection = nil
            heartbeat?.invalidate()
        case .sendPing:
            let t = UInt64(Date().timeIntervalSince1970 * 1000)
            Task { try? await connection?.send(.ping(t: t)) }
        case .schedule(let after):
            timer?.cancel()
            let w = DispatchWorkItem { [weak self] in self?.feed(.timerFired) }
            timer = w
            DispatchQueue.main.asyncAfter(deadline: .now() + after, execute: w)
        case .startDiscovery:
            discovery.find(agentId: pairing.agentId) { [weak self] hosts in
                if hosts.isEmpty { self?.feed(.discoveryFailed) }
                else {
                    PairingStore.updateHosts(hosts + (self?.machine.hosts ?? []), limit: 4)
                    self?.feed(.discovered(hosts: hosts))
                }
            }
        case .hint(let h):
            if h == .needsPairing { onNeedsPairing?() }
        }
    }

    private func connect(_ host: String) {
        generation += 1
        let gen = generation
        connection?.close()
        var u = URLComponents()
        u.scheme = "wss"
        u.host = host.contains(":") ? "[\(host)]" : host // IPv6 要加中括號
        u.port = Int(pairing.port)
        u.path = "/ws"
        guard let url = u.url else { feed(.connectFailed(.other)); return }
        let c = AgentConnection(url: url, fingerprint: pairing.fingerprint)
        connection = c
        status.host = host
        let hello = Message.hello(protocol: .client, client: Self.client, token: token, caps: ["telemetry", "ui", "cast"])
        Task { [weak self] in
            do {
                let reply = try await c.handshake(hello)
                await MainActor.run {
                    guard let self, gen == self.generation else { return }
                    guard case let .helloAck(_, agent, _, sid, hb) = reply else {
                        self.feed(.connectFailed(.other)); return
                    }
                    self.status.agentName = agent.agentName
                    self.status.sessionId = sid
                    self.status.connects += 1
                    self.feed(.connectSucceeded(sessionId: sid))
                    self.reportWifiReconnect()
                    self.startHeartbeat(interval: Double(hb) / 1000)
                    self.receiveLoop(c, gen: gen)
                }
            } catch let AgentConnection.ConnectError.rejected(code, _) {
                await MainActor.run { if gen == self?.generation { self?.feed(.rejected(code)) } }
            } catch let AgentConnection.ConnectError.failed(kind, _) {
                await MainActor.run { if gen == self?.generation { self?.feed(.connectFailed(kind)) } }
            } catch {
                await MainActor.run { if gen == self?.generation { self?.feed(.connectFailed(.other)) } }
            }
        }
    }

    private func startHeartbeat(interval: TimeInterval) {
        heartbeat?.invalidate()
        heartbeat = Timer.scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in
            self?.feed(.heartbeatTick)
        }
    }

    private func receiveLoop(_ c: AgentConnection, gen: Int) {
        Task { [weak self] in
            while true {
                do {
                    let m = try await c.receive()
                    await MainActor.run {
                        guard let self, gen == self.generation else { return }
                        switch m {
                        case let .pong(t, _):
                            self.status.rttMs = Date().timeIntervalSince1970 * 1000 - Double(t)
                            self.feed(.pongReceived)
                        case let .ui(data):
                            self.onUi?(data)
                        case let .cast(data):
                            self.onCast?(data)
                        default:
                            break
                        }
                    }
                } catch {
                    await MainActor.run { if gen == self?.generation { self?.feed(.disconnected) } }
                    return
                }
            }
        }
    }

    private func publish() {
        switch machine.state {
        case .idle: status.state = "idle"
        case .offline: status.state = "offline"
        case .connecting: status.state = "connecting"
        case .connected: status.state = "connected"
        case .waiting: status.state = "waiting"
        case .discovering: status.state = "discovering"
        case .stopped: status.state = "stopped"
        }
        switch machine.hint {
        case .none: status.hint = "none"
        case .noNetwork: status.hint = "no_network"
        case .unreachable(let iso): status.hint = iso ? "ap_isolation" : "unreachable"
        case .needsPairing: status.hint = "needs_pairing"
        case .needsUpdate: status.hint = "needs_update"
        }
        onStatus?(status)
    }
}

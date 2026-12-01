import Foundation

/// 重連狀態機（M1 1.6）。純邏輯、不碰網路：輸入事件、輸出要執行的動作（Effect），
/// 時間與亂數由外部注入，所以每條路徑都能在單元測試裡逐步驗證。
///
/// 規則：
/// - 退避：0.5 s 起跳、每次加倍、上限 5 s，再乘上 ±20% jitter（避免多支手機同時重連）。
///   上限壓在 5 s 是為了 M1 門檻「Wi-Fi 恢復後 10 秒內重連」：就算沒收到網路變化通知，最慢 6 s 也會再試。
/// - 網路恢復（NWPathMonitor）、Agent 斷線：立刻重試，不等退避。
/// - QR 帶來的 IP 一輪都失敗、而且連續兩輪 → 改用 mDNS 以 agent id 重新解析 IP（電腦換 IP 的情況）。
/// - 連線中每個心跳間隔送 ping；超過 2 個間隔沒收到 pong 就視為斷線（Wi-Fi 半死時 TCP 不會馬上報錯）。
/// - `unauthorized`：停止重試、回到配對畫面；`unsupported_version`：停止並提示更新。
/// - AP 隔離：連續逾時（不是被拒）且 mDNS 也找不到 → 提示「可能是訪客網路／AP 隔離」。
public struct ReconnectMachine {
    public struct Policy: Sendable {
        public var base: TimeInterval = 0.5
        public var cap: TimeInterval = 5
        public var jitter: Double = 0.2
        public var heartbeat: TimeInterval = 5
        public var missedPongs: Double = 2
        public var roundsBeforeDiscovery = 2
        public var timeoutsForIsolationHint = 3
        public init() {}
    }

    public enum FailureKind: Equatable, Sendable {
        /// TCP／TLS 逾時：對方沒回應（關機、換 IP、AP 隔離）
        case timeout
        /// 連線被拒：主機在、但 Agent 沒在跑（例如正在重啟）
        case refused
        /// 憑證指紋不符：不是我們配對的那台，視同失敗、不重試這個 host
        case pinMismatch
        case other
    }

    public enum Hint: Equatable, Sendable {
        case none
        case noNetwork
        /// 一直連不到；suspectIsolation = 連續逾時且 mDNS 也找不到
        case unreachable(suspectIsolation: Bool)
        case needsPairing
        case needsUpdate
    }

    public enum State: Equatable, Sendable {
        case idle
        case offline
        case connecting(host: String)
        case connected(sessionId: String)
        case waiting(until: TimeInterval)
        case discovering
        /// 終止狀態：要使用者處理（重新配對、更新 App）
        case stopped
    }

    public enum Input: Equatable, Sendable {
        case start
        case networkChanged(available: Bool)
        case connectSucceeded(sessionId: String)
        case connectFailed(FailureKind)
        case rejected(ErrorCode)
        case disconnected
        case timerFired
        case heartbeatTick
        case pongReceived
        case discovered(hosts: [String])
        case discoveryFailed
    }

    public enum Effect: Equatable, Sendable {
        case connect(host: String)
        case close
        case sendPing
        case schedule(after: TimeInterval)
        case startDiscovery
        case hint(Hint)
    }

    public private(set) var state: State = .idle
    public private(set) var hint: Hint = .none
    public private(set) var hosts: [String]
    public let policy: Policy

    private var hostIndex = 0
    private var triedThisRound = 0
    private var failedRounds = 0
    private var attempt = 0
    private var consecutiveTimeouts = 0
    private var lastPong: TimeInterval = 0
    private var networkAvailable = true
    private let random: () -> Double

    /// - random: 回傳 [0, 1) 的亂數；測試時固定
    public init(hosts: [String], policy: Policy = Policy(), random: @escaping () -> Double = { Double.random(in: 0..<1) }) {
        self.hosts = hosts
        self.policy = policy
        self.random = random
    }

    public mutating func handle(_ input: Input, now: TimeInterval) -> [Effect] {
        if case .stopped = state { return [] }
        switch input {
        case .start:
            return connectNow()

        case .networkChanged(let available):
            networkAvailable = available
            if !available {
                let wasConnected: Bool = { if case .connected = state { return true }; return false }()
                state = .offline
                return (wasConnected ? [.close] : []) + setHint(.noNetwork)
            }
            // 網路回來：可能換了 Wi-Fi／IP，重設退避立刻試
            if case .connected = state { return [] }
            resetBackoff()
            return connectNow()

        case .connectSucceeded(let sid):
            state = .connected(sessionId: sid)
            lastPong = now
            resetBackoff()
            failedRounds = 0
            return setHint(.none)

        case .connectFailed(let kind):
            guard case .connecting = state else { return [] }
            consecutiveTimeouts = kind == .timeout ? consecutiveTimeouts + 1 : 0
            return nextAfterFailure(now: now)

        case .rejected(let code):
            switch code {
            case .unauthorized:
                state = .stopped
                return [.close] + setHint(.needsPairing)
            case .unsupportedVersion:
                state = .stopped
                return [.close] + setHint(.needsUpdate)
            default:
                guard case .connecting = state else { return [] }
                return nextAfterFailure(now: now)
            }

        case .disconnected:
            guard case .connected = state else { return [] }
            // Agent 重啟或 Wi-Fi 閃斷：先立刻重試同一個 host
            resetBackoff()
            return connectNow()

        case .timerFired:
            guard case .waiting(let until) = state, now >= until - 0.001 else { return [] }
            return connectNow()

        case .heartbeatTick:
            guard case .connected = state else { return [] }
            if now - lastPong > policy.heartbeat * policy.missedPongs {
                resetBackoff()
                return [.close] + connectNow()
            }
            return [.sendPing]

        case .pongReceived:
            lastPong = now
            return []

        case .discovered(let found):
            guard case .discovering = state else { return [] }
            // mDNS 找到的新 IP 放前面，舊的留著備用
            hosts = found + hosts.filter { !found.contains($0) }
            hostIndex = 0
            triedThisRound = 0
            failedRounds = 0
            return connectNow()

        case .discoveryFailed:
            guard case .discovering = state else { return [] }
            let isolation = consecutiveTimeouts >= policy.timeoutsForIsolationHint
            return setHint(.unreachable(suspectIsolation: isolation)) + backoff(now: now)
        }
    }

    // MARK: - 內部

    private mutating func connectNow() -> [Effect] {
        guard networkAvailable else {
            state = .offline
            return setHint(.noNetwork)
        }
        guard !hosts.isEmpty else {
            state = .discovering
            return [.startDiscovery]
        }
        let host = hosts[hostIndex % hosts.count]
        state = .connecting(host: host)
        return [.connect(host: host)]
    }

    private mutating func nextAfterFailure(now: TimeInterval) -> [Effect] {
        triedThisRound += 1
        hostIndex = (hostIndex + 1) % max(hosts.count, 1)
        if triedThisRound < hosts.count {
            return connectNow() // 這一輪還有別的 IP 沒試
        }
        triedThisRound = 0
        failedRounds += 1
        if failedRounds >= policy.roundsBeforeDiscovery {
            failedRounds = 0
            state = .discovering
            return [.startDiscovery]
        }
        return backoff(now: now)
    }

    private mutating func backoff(now: TimeInterval) -> [Effect] {
        attempt += 1
        let delay = Self.delay(attempt: attempt, policy: policy, random: random())
        state = .waiting(until: now + delay)
        return [.schedule(after: delay)]
    }

    /// 第 n 次退避的等待秒數（n 從 1 開始）
    public static func delay(attempt: Int, policy: Policy, random: Double) -> TimeInterval {
        let raw = min(policy.cap, policy.base * pow(2, Double(max(attempt, 1) - 1)))
        return raw * (1 + policy.jitter * (random * 2 - 1))
    }

    private mutating func resetBackoff() {
        attempt = 0
        triedThisRound = 0
    }

    private mutating func setHint(_ h: Hint) -> [Effect] {
        guard h != hint else { return [] }
        hint = h
        return [.hint(h)]
    }
}

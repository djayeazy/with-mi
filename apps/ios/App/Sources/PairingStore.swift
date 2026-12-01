import Foundation
import Security
import WithMiKit

/// 配對資料：token 存 Keychain（只在本機、解鎖後可讀），其餘存 UserDefaults。
struct Pairing: Codable, Equatable {
    var agentId: String
    var agentName: String
    var hosts: [String]
    var port: UInt16
    var fingerprint: String
}

enum PairingStore {
    private static let service = "tw.withmi.agent-token"
    private static let defaultsKey = "withmi.pairing"

    /// 手機的裝置 ID：第一次啟動產生，之後固定（Agent 用它對應 token）
    static var deviceId: String {
        let k = "withmi.deviceId"
        if let id = UserDefaults.standard.string(forKey: k) { return id }
        let id = UUID().uuidString
        UserDefaults.standard.set(id, forKey: k)
        return id
    }

    static func load() -> (Pairing, String)? {
        guard let data = UserDefaults.standard.data(forKey: defaultsKey),
              let p = try? JSONDecoder().decode(Pairing.self, from: data),
              let token = readToken(account: p.agentId) else { return nil }
        return (p, token)
    }

    struct KeychainError: Error, CustomStringConvertible {
        let status: OSStatus
        var description: String { "Keychain 寫入失敗（OSStatus \(status)）" }
    }

    static func save(_ p: Pairing, token: String) throws {
        let status = writeToken(token, account: p.agentId)
        guard status == errSecSuccess else { throw KeychainError(status: status) }
        UserDefaults.standard.set(try? JSONEncoder().encode(p), forKey: defaultsKey)
    }

    static func clear() {
        if let data = UserDefaults.standard.data(forKey: defaultsKey),
           let p = try? JSONDecoder().decode(Pairing.self, from: data) {
            SecItemDelete(query(account: p.agentId) as CFDictionary)
        }
        UserDefaults.standard.removeObject(forKey: defaultsKey)
    }

    /// mDNS 找到的新 IP 寫回，下次啟動先試。去重並只留前 limit 個，避免每次重新解析都把清單越堆越長
    static func updateHosts(_ hosts: [String], limit: Int) {
        guard let (p, token) = load() else { return }
        var seen = Set<String>()
        var q = p
        q.hosts = Array(hosts.filter { seen.insert($0).inserted }.prefix(limit))
        try? save(q, token: token)
    }

    private static func query(account: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: service,
         kSecAttrAccount as String: account]
    }

    private static func readToken(account: String) -> String? {
        var q = query(account: account)
        q[kSecReturnData as String] = true
        var out: AnyObject?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }

    private static func writeToken(_ token: String, account: String) -> OSStatus {
        SecItemDelete(query(account: account) as CFDictionary)
        var q = query(account: account)
        q[kSecValueData as String] = Data(token.utf8)
        // 開機後第一次解鎖即可讀：看板模式重開機後要能自己連線
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        return SecItemAdd(q as CFDictionary, nil)
    }
}

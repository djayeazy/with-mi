import CryptoKit
import Foundation
import Security

/// 憑證 pinning：不看 CA，只比對伺服器葉憑證 DER 的 SHA-256 是否等於配對時拿到的指紋。
/// 與 Rust 版 `PinnedVerifier`（apps/agent/core/tests/tls_pinning.rs）規則相同。
public final class PinnedSessionDelegate: NSObject, URLSessionDelegate, @unchecked Sendable {
    public let fingerprint: String

    public init(fingerprint: String) {
        self.fingerprint = fingerprint.lowercased()
    }

    public static func sha256Hex(_ der: Data) -> String {
        SHA256.hash(data: der).map { String(format: "%02x", $0) }.joined()
    }

    public func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
                           completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = challenge.protectionSpace.serverTrust,
              let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate],
              let leaf = chain.first
        else {
            completionHandler(.performDefaultHandling, nil)
            return
        }
        let der = SecCertificateCopyData(leaf) as Data
        if Self.sha256Hex(der) == fingerprint {
            completionHandler(.useCredential, URLCredential(trust: trust))
        } else {
            completionHandler(.cancelAuthenticationChallenge, nil)
        }
    }
}

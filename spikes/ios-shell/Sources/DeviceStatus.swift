import Foundation
import UIKit

/// DeviceStatus — 提供 Web API 拿不到的裝置狀態（對應 Android 的 DeviceStatus.kt）
///
/// iOS 沒有公開的電池溫度 API，改用 `ProcessInfo.thermalState` 判斷發熱降頻：
/// M0 門檻「30 分鐘連續播放 thermalState 不到 .serious」以此為唯一依據。
/// WKWebView 也沒有 navigator.getBattery()，電量同樣由這裡提供。
enum DeviceStatus {
    static func json() -> String {
        let d = UIDevice.current
        let o: [String: Any] = [
            "platform": "ios",
            "batteryLevel": d.batteryLevel >= 0 ? Double(d.batteryLevel) : NSNull(),
            "batteryCharging": d.batteryState == .charging || d.batteryState == .full,
            "thermalStatus": thermalName(ProcessInfo.processInfo.thermalState),
            "lowPowerMode": ProcessInfo.processInfo.isLowPowerModeEnabled,
            "model": modelIdentifier(),
            "systemVersion": d.systemVersion,
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: o) else { return "null" }
        return String(decoding: data, as: UTF8.self)
    }

    static func thermalName(_ s: ProcessInfo.ThermalState) -> String {
        switch s {
        case .nominal: return "nominal"
        case .fair: return "fair"
        case .serious: return "serious"
        case .critical: return "critical"
        @unknown default: return "unknown"
        }
    }

    /// 例：iPhone14,5。UIDevice.model 只會給 "iPhone"，不夠標註量測表
    static func modelIdentifier() -> String {
        var u = utsname()
        uname(&u)
        return withUnsafeBytes(of: &u.machine) { raw in
            String(decoding: raw.prefix(while: { $0 != 0 }), as: UTF8.self)
        }
    }
}

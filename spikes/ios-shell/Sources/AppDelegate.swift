// With Mi P0 / 0.4 — iOS 最小接收殼
//
// 刻意不用 SwiftUI：iOS 15 起就能跑的最少程式碼，只要一個全螢幕 WKWebView。
// 但必須採用 UIScene 生命週期：iOS 27 對沒採用的 App 會在建立場景時直接中斷
// （_UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption，SIGTRAP）。

import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication,
                     didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        // 看板用途：螢幕不可自動關閉，否則 10 分鐘量測會在中途鎖屏
        application.isIdleTimerDisabled = true
        UIDevice.current.isBatteryMonitoringEnabled = true
        #if DEBUG
        SpeedTestServer.shared.start()   // T-19 USB 測速；Release 不含
        UsbRelay.ice.start()             // T-20 WebRTC 走 USB 的中繼
        UsbRelay.signal.start()          // H-14 信令走 USB 的中繼（-ws ws://127.0.0.1:47920/ws）
        #endif
        return true
    }

    func application(_ application: UIApplication,
                     configurationForConnecting connectingSceneSession: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let config = UISceneConfiguration(name: nil, sessionRole: connectingSceneSession.role)
        config.delegateClass = SceneDelegate.self
        return config
    }

    /// 信令伺服器位址的優先序：
    ///   1. 啟動參數 `-ws ws://...`（devicectl launch 帶入；UserDefaults 的 argument domain 會自動解析）
    ///   2. Info.plist 的 WithMiDefaultWS（建置腳本寫入 Mac 的區網 IP）
    static func resolveWSURL() -> URL {
        let s = UserDefaults.standard.string(forKey: "ws")
            ?? Bundle.main.object(forInfoDictionaryKey: "WithMiDefaultWS") as? String
            ?? "ws://192.168.0.1:8090/ws"
        NSLog("[withmi] wsURL=%@", s)
        return URL(string: s)!
    }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
               options connectionOptions: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let w = UIWindow(windowScene: windowScene)
        w.rootViewController = WebViewController(wsURL: AppDelegate.resolveWSURL())
        w.makeKeyAndVisible()
        window = w
    }
}

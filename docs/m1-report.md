# M1 基礎骨架驗收報告

> 狀態：**正式版**（2026-10-29 23:55 定稿；沿革：10-28 00:30 草稿、21:15 補 iOS 實機、10-29 補 Android 與 CI 簽章）。分支 `feature/p1-skeleton`；M0（PR #1）10-29 合併進 main 後已併入 main，`feature/p1-android` 也已合併回來。
> 範圍：依 D-17 先做 iOS 與 Mac Agent；Android 殼（1.4）在 iOS 完成後做（2026-10-29 起，分支 `feature/p1-android`，PD-13 用 git worktree `~/code/with_mi-android`）。
> 原則：只採用量測數據，每項附原始 log 路徑。

## 1. 驗收門檻

| 指標 | 條件 | 現況 | 判定 | 原始 log |
|---|---|---|---|---|
| 配對 | 簽章版 Agent 與 Android、iOS 各一台用 QR 配對成功 | **iOS 實機（XS Max、iOS 18.5）以相機掃 QR 配對成功**（2026-10-28 20:53，Agent 為開發版，未簽章）；第一次 QR 太大、手機只能橫掃，130 秒內沒掃成（`p1-pair-20261028-204646.*` 空白），之後 QR 改半格字元、掃描畫面開放直向（見 §3）。**Android 16 模擬器（API 36）以 adb 帶入配對碼配對成功**（2026-10-29 10:11，不經相機；`scripts/p1/android-pair.sh`）；Android 實機待 H-18；簽章版待 H-12 | ✅ iOS 實機、Android 模擬器（D-22）；Agent 為開發版 | `logs/p1-pair-20261028-205206.jsonl` |
| 重連 | 手機斷 Wi-Fi 30 秒後恢復，10 秒內自動重連（20 次 100%） | 狀態機單元測試模擬通過（Swift、Kotlin 各一套，同一組情境）。**Android 16 模擬器 adb 自動 20/20**（D-19 的判定方式，`svc wifi` 關 30 秒再開；先 `svc data disable` 關掉模擬器的 LTE，否則斷 Wi-Fi 後改走行動網路不會斷線）：Wi-Fi 恢復 → 連上中位數 35 ms、最慢 2304 ms（`logs/p1-android/p1-reconnect-adb-20261029-101320.*`）。模擬器的網路恢復比實機快很多，門檻判定仍以 Android 實機為準（H-18）。**iOS 實機手動抽測 5/5**（D-19）：Wi-Fi 恢復 → 連上 39、73、236、324、5638 ms，中位數 236 ms；斷線 51～86 秒。第 3 次 5.6 秒仍在門檻內；推測是退避等待（上限 5 秒）剛好錯過網路恢復，未另外驗證。20 次判定依 D-19 等 Android adb | ✅ Android 模擬器 20/20（D-19、D-22）＋ iOS 實機抽測 5/5 | `apps/ios/WithMiKit/Tests/…/ReconnectMachineTests.swift`；`logs/p1-reconnect-manual-20261028-210355.*` |
| Agent 重啟 | Agent 重啟後手機 10 秒內自動重連（20 次） | **iOS 實機 20/20**，中位數 3695 ms、最慢 3898 ms（停機 2 秒）；iOS 模擬器 20/20，中位數 2778 ms；**Android 16 模擬器 20/20**，中位數 2961 ms、最慢 3352 ms | ✅ | `logs/p1-agent-restart-20261028-210140.*`；Android `logs/p1-android/p1-agent-restart-20261029-101131.*`；模擬器 `logs/p1-agent-restart-20261028-001928.*` |
| 安全 | 錯誤 token、過期密鑰、指紋不符都被拒絕 | Rust 整合測試 12 項 + Swift 連真 Agent 4 項全數通過 Kotlin（Android kit）連真 Agent 4 項也通過（CI）。 | ✅ | CI；`cargo test -p withmi-agent-core`、`swift test` |
| CI | 推 tag 產出已簽章 macOS 與 Windows 安裝檔 | 2026-10-29 推測試 tag `v0.1.0-test.2`（CI run 40895795273，兩個平台都成功）：**macOS** universal dmg（x86_64＋arm64）以 `Apple Development: <Apple ID> (<憑證 ID>)` 簽章，`codesign --verify --deep --strict` 通過；Gatekeeper `spctl` 拒絕（預期：Apple Development 不能公證，發佈需要 Developer ID）。**Windows** NSIS 安裝檔**沒有 Authenticode 簽章**（沒有 Windows 程式碼簽章憑證，憑證採購見 development-plan）。更新檔（`.app.tar.gz`）已用 updater 金鑰簽出 `.sig`。第一次 `v0.1.0-test.1` 失敗：`createUpdaterArtifacts` 需要 `plugins.updater.pubkey`，已修正 release.yml | ⚠️ macOS 通過；Windows 待憑證（D-24） | CI run 40895795273；`logs/p1-release-updater-local.log` |

## 2. 已完成項目

| 編號 | 內容 | 驗證 |
|---|---|---|
| 1.1 | Rust workspace（`packages/protocol`、`apps/agent/core`、`apps/agent/app`）、iOS（`apps/ios/App`、`apps/ios/WithMiKit`）、`packages/web`。Tauri 2 App：系統匣、開機自啟（LaunchAgent）、單一執行個體、設定視窗 | 建置通過；`.app` 打包成功 |
| 1.2 | axum WebSocket、訊息協定 v1（`packages/protocol/PROTOCOL.md`）、hello 交握與版本協商 | 跨語言 fixtures：Rust 與 Swift 讀同一組 JSON |
| 1.3 | 一次性密鑰（120 秒、用過即廢）換長效 token（只存 SHA-256）、TLS 自簽憑證＋SHA-256 指紋 pinning、mDNS（`_withmi._tcp`，TXT 含 id／fp）、配對 QR | 見 §1「安全」；mDNS 0.8 秒內瀏覽得到 |
| 1.5 | iOS 殼：WKWebView、`isIdleTimerDisabled`、`NSLocalNetworkUsageDescription`、`NSBonjourServices`、UIScene、QR 掃描、Keychain（`AfterFirstUnlockThisDeviceOnly`） | 模擬器配對與連線 |
| 1.6 | 重連狀態機（純邏輯、可單元測試）：心跳、指數退避（0.5→5 s，±20% jitter）、網路恢復立刻重試、兩輪失敗改用 mDNS 重新解析 IP、AP 隔離提示 | 11 項單元測試 |
| 1.7 | GitHub Actions：Rust（macOS／Windows）、clippy `-D warnings`、WithMiKit（含連真 Agent）、iOS 模擬器建置；release.yml | CI 綠燈 |
| 1.4 | Android 殼（`apps/android`）：`kit`（純 Kotlin/JVM：協定、配對 URI、憑證 pinning、OkHttp WebSocket、重連狀態機，與 WithMiKit 逐條對應）與 `app`（WebView＋WebViewAssetLoader 載入共用的 `packages/web`、`FLAG_KEEP_SCREEN_ON`、隱藏系統列因應 Android 15 edge-to-edge、`onRenderProcessGone` 重建 WebView、ZXing 掃 QR 可直可橫、Keystore AES-GCM 加密 token、NsdManager mDNS、ConnectivityManager 網路監看、`wifi_reconnect` 遙測）。minSdk 24、targetSdk 36 | kit 19 項測試（含連真 Agent 4 項）；Android 16 模擬器配對與重連，見 §1 |
| 1.8 | 遙測通道：手機端每 5 秒回報（fps、heap），Agent 寫成 JSONL；手機端 debug 面板（右上角點擊開啟） | `logs/p1-sim-pair.jsonl` 有 telemetry 列 |

## 3. 偏離與待決

- **iOS 無法用指令切換 Wi-Fi**：Android 用 `adb svc wifi`，iOS 沒有對應方法。可行做法：
  1. 手動切 Wi-Fi 20 次（約 20 分鐘，需要 Wei）。
  2. 改從電腦端製造斷線：Mac mini 是有線網路，關網卡或用 pf 擋封包都需要管理員權限，而且會切斷遠端連線。
     試過不需權限的替代法「暫停 Agent 行程 30 秒」，但核心在暫停期間仍會接住手機的新連線，恢復後 25～30 ms 就「連上」，量不到真正的重連時間，**不採用**（`logs/p1-reconnect-freeze-20261028-101104.*`）。
  3. 等 Android（D-17）用 `adb svc wifi` 自動跑，iOS 只做少量手動抽測。
  量測工具已備好：App 在 Wi-Fi 恢復後重連成功時，回報「Wi-Fi 恢復 → 連上」的毫秒數（遙測 `kind=wifi_reconnect`，手機單一時鐘）；`scripts/p1/wifi-reconnect-test.sh` 支援 `manual`（逐次提示關／開 Wi-Fi）與 `adb` 兩種模式。iOS 模擬器無法切 Wi-Fi，這段量測程式要到實機才驗證得到。
  **已決定（D-19，Wei 2026-10-28）：採做法 3。** Android 用 adb 自動跑 20 次作為門檻判定；iOS 回家後手動抽測 3～5 次，補平台差異。
- **macOS 防火牆**：開發版 Agent 未簽章，防火牆擋住區網連入（H-10）。模擬器測試改走 `127.0.0.1`。正式版簽章後只需允許一次。2026-10-28 重建後防火牆清單仍是「允許」，實機配對與重連都由區網連入成功。
- **配對 QR 的使用性（Wei 實測回饋，2026-10-28）**：終端機 QR 原本「兩字元一格」太大，改為半格字元（一字元上下兩格），面積約剩四分之一；App 原本只支援橫向，掃 QR 只能橫拿，改為看板維持橫向、掃描畫面可直向。兩項改動已建置安裝，**尚未重新實掃驗證**。
- **Xcode 帳號**：10-28 建置 With Mi App 時 Xcode 帳號清單是空的（No Accounts），Wei 重新登入後才能取得 `tw.withmi.app` 的 profile（H-15）。
- **最低支援版本**：iOS 17（D-18，Wei 2026-10-28）。iOS 17.0 模擬器已驗證（M0 T-11）；apps/ios 與 WithMiKit 的 deployment target 改為 17.0。

- **Android 門檻用模擬器判定**（D-22，Wei 2026-10-29）：手邊沒有 Android 實機，配對、Agent 重啟、重連先以 Android 16 模擬器（API 36）判定；找到實機（H-18）再補測，結果不同以實機為準。模擬器網路恢復即時，重連時間會比實機短。
- **Windows 程式碼簽章憑證延後採購**（D-24，Wei 2026-10-29）：等 macOS 版完善再買，M1「CI」門檻的 Windows 部分維持未簽。macOS 目前用 Apple Development 簽章，不能公證，正式發佈還需要 Developer ID。
- **配對用的是開發版 Agent**：CI 已能產出簽章版 dmg，但實機配對與重啟測試用的是 `target/debug/withmi-agentd`，簽章版 App 尚未另外跑一輪。
- **Android 17 本機網路權限**（B-2，2026-10-30 查證，來源：developer.android.com/privacy-and-security/local-network-permission）：
  - **影響範圍**：App 的 targetSdk 升到 37（Android 17）之後，連區網位址的流量預設會被擋。範圍包含 TCP／UDP 連區網 IP、mDNS、`NsdManager`、OkHttp，而且 WebView 跟著 App 的權限走。With Mi 的 WebSocket 連線與 mDNS 找電腦都在範圍內。
  - **被擋時的現象**：TCP 通常表現成逾時，UDP 回 `EPERM`。在手機上看起來就是「找不到電腦」，不容易聯想到是權限問題。
  - **目前不受影響**：App 是 targetSdk 36，持有 INTERNET 權限就會自動拿到本機網路權限。官方明講 targetSdk ≤ 36 時不要宣告、也不要在執行時要求 `ACCESS_LOCAL_NETWORK`，所以**現在不改 targetSdk、不加權限**。
  - **升到 37 時要做的事**：
    1. manifest 宣告 `android.permission.ACCESS_LOCAL_NETWORK`（屬於「附近的裝置」權限群組）。
    2. 連線前先檢查權限，沒有就跳權限請求，並加一段說明畫面：「With Mi 要連到同一個 Wi-Fi 上的電腦」。
    3. 使用者拒絕時，重連狀態機要給明確提示，例如新增 hint `needs_local_network`，不能只顯示「找不到電腦」。
    4. 另一條路：`NsdManager` 的系統選擇器（`DiscoveryRequest.FLAG_SHOW_PICKER`）。使用者從系統畫面選到的服務，不需要這個權限就能連。但 With Mi 是用 QR 配對、IP 直連，不適合當主流程。
  - **Android 16 模擬實測（2026-10-30 08:40，第二台模擬器 AVD withmi-lnp，M2 soak 同時在另一台照跑）**：
    - 方法：`adb shell am compat enable RESTRICT_LOCAL_NETWORK tw.withmi.app` 後重開機，再啟動 App。
    - 開啟限制：60 秒內 0 次連上 Agent（10.0.2.2:47801）。App 反覆走「重試 → mDNS 找電腦」，最後顯示 **「這個 Wi-Fi 可能擋住了裝置互連」（AP 隔離提示）**，確認會誤導使用者。
    - 關掉限制（`am compat disable` 後重開機）：3 秒內重新連上。
    - 原始資料：`logs/B-2/lnp-0-baseline.png`、`lnp-1-restricted.png`、`lnp-1-logcat.txt`、`lnp-2-restored.png`。
    - 結論：升 targetSdk 37 時，上面第 3 點的獨立提示是必要的。重連狀態機目前分不出「權限被擋」和「AP 隔離」，要在連線前先檢查權限。

## 4. 下一步

1. ~~H-10 → H-11：iPhone 實機配對，跑 Agent 重啟 20 次~~（2026-10-28 完成）。
2. ~~H-12：填 secrets 後推測試 tag，驗證 release.yml~~（2026-10-29 完成：macOS 已簽章、Windows 未簽）。
3. ~~iOS Wi-Fi 重連手動抽測 3～5 次~~（2026-10-28 完成，5/5）。
4. 下次配對時順便驗證縮小後的 QR 與直向掃描。
5. ~~iOS 完成後做 1.4 Android 殼（D-17）~~（2026-10-29 模擬器驗證完成，實機待 H-18）。
6. 有 Android 實機時補測（H-18）；~~查證 Android 17 本機網路權限（B-2）~~（10-30 已查證並在模擬器實測，見 §3）。
7. M1 合併後開 M2（`docs/prompts/M1-M6-dispatch.md`，分支 `feature/p2-ui-widgets`）。

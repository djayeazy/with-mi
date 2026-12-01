# With Mi 從零到 v1.0 的開發工作規劃

> 注意：手機最低版本（現為 iOS 17，D-18）與 Android 範圍（D-13、D-17、PD-13）以 PROJECT_STATE.md 決策為準，本文內的 iOS 15／Android 7 為原規劃。

**結論先講：** With Mi 從零開發到「可正常操作」的 v1.0，估計需要 **約 36 人週**。全職 1 人自 2026-11-02 開工，**約 2027-07 中旬**可正式上架；兼職 1 人在 1.5 倍日曆時間下約 **2027-12 初**完成，2 倍則約 **2028-03 底**完成。整份時程的關鍵路徑是「視窗投射（擷取 → H.264 編碼 → WebRTC → 舊手機 WebView 解碼）」，所以 Phase 0 先用 4 週做技術驗證（spike），驗證通過才投入介面與 Widget。研究推翻了好幾個原先的假設：webrtc-rs 已凍結功能，改用 str0m 或 Pion sidecar；Spotify Web API 對個人開發者幾乎等於封閉，改走作業系統層的媒體控制；Google Photos 只剩 Picker API；手機端最低版本訂為 iOS 15 與 Android 7；macOS 擷取必須走 `SCContentSharingPicker`，否則每月都會跳出確認提示。外部的固定時程（Play 新個人帳號需 12 人連續 14 天封閉測試、App Store 首審與 4.2 退件風險、Windows 簽章憑證採購）要跟開發並行提前啟動，不能排在最後。最接近的競品 Desko（只有 Widget）與 Deskreen（只有投射）都只做到一半，因此 **v1.0 必須同時具備 Widget 與視窗投射，而且 macOS 與 Windows 要對等**，否則沒有差異化。

> **標示原則：** 本文所有「人週」、「週數」、「日期」都是**規劃估算**，不是外部資料，依據為研究筆記中的模組估算加上單人開發的經驗值。有附來源連結的才是查證過的事實。標為「（未查證）」的項目，必須在 Phase 0 或採購前再確認一次。
>
> **修訂 2026-10-28：** 新增 1.4「投射傳輸參數與 USB 2.0 頻寬試算」、P0 工作項目 0.6、M0 門檻三項、風險 R18；M0 所有量測結果統一記錄在《With Mi M0 測試結果》。

---

## 1. 技術決策總表：研究推翻了 6 項原先假設

### 1.1 各模組選型與理由

| 模組 | 選型 | 理由 | 被排除方案 |
|---|---|---|---|
| 電腦端外殼 | **Tauri 2.x**（Rust 核心 + Web UI） | 官方提供 `autostart`、`updater` 外掛，系統匣內建（[Tauri updater](https://v2.tauri.app/plugin/updater/)、[autostart](https://v2.tauri.app/release/autostart/v2.0.0/)）。常駐 Agent 很在意體積與 RAM，Web UI 也能和手機端共用版面 schema | Electron：每份安裝檔多 100 MB 以上，常駐時 RAM 偏高。原生 SwiftUI + WinUI：UI 工作量約加倍 |
| 更新機制 | Tauri updater + 靜態 JSON（GitHub Releases） | 簽章是強制的，**私鑰遺失後既有安裝就無法更新**，需要列入金鑰保管 SOP（[Tauri updater](https://v2.tauri.app/plugin/updater/)） | — |
| 系統監控 | `sysinfo`（CPU/RAM/網路/磁碟）＋ Apple Silicon 用 `macmon`（IOReport，**免 sudo**）＋ Windows 用 PDH（GPU 使用率）與 NVML（NVIDIA 溫度） | macmon 不需要 root 就能讀到 GPU 使用率、溫度與功耗（[macmon](https://docs.rs/crate/macmon/0.8.2/source/readme.md)）。sysinfo 在 2026 年加入了 GPU 支援（[sysinfo GPU](https://blog.guillaume-gomez.fr/articles/2026-06-20+sysinfo%3A+Getting+GPUs)） | `powermetrics`（需要 sudo） |
| macOS 擷取 | ScreenCaptureKit + **`SCContentSharingPicker`** + `sourceRect` 裁切 | 不走系統挑選器的話，會跳出「繞過系統私人視窗挑選器」警示，並且約每月要重新確認一次（[Apple DTS 765103](https://developer.apple.com/forums/thread/765103)、[9to5Mac](https://9to5mac.com/2024/10/07/macos-sequoia-screen-recording-popups/)） | `SCShareableContent` 直接擷取。WebView 內的 `getDisplayMedia`：在 Tauri macOS 會失敗（[tauri#2338](https://github.com/tauri-apps/tauri/issues/2338)） |
| Windows 擷取 | Windows.Graphics.Capture，經 `windows-capture` crate | MIT 授權，2.0.1 版內建硬體編碼器（[windows-capture](https://github.com/NiiightmareXD/windows-capture)） | DXGI 複製：只作為備援 |
| 編碼 | macOS 用 VideoToolbox，Windows 用 Media Foundation H.264 MFT（含 NVENC/AMF/QSV 備援）；參數見 1.4 | Sunshine 的經驗是，各家 GPU 編碼器組合是維護量最大的地方，應盡量靠作業系統的抽象層（[Sunshine](https://github.com/LizardByte/Sunshine)） | 自己逐一串接各廠商 SDK；HEVC／AV1（舊手機多半不支援硬體解碼） |
| 串流傳輸 | **str0m（Sans-I/O，純 Rust）為首選，Pion（Go）sidecar 為備案**，P0 實測後二選一 | webrtc-rs v0.17 已凍結功能，而且有約 111 KiB × 連線數的記憶體洩漏，後繼版 v0.20 排在 2026 Q4 之後（[webrtc.rs](https://webrtc.rs/blog/2026/01/31/webrtc-v0.17.0-feature-freeze-sansio-shift.html)、[str0m](https://docs.rs/crate/str0m/latest)） | **webrtc-rs（原先假設，已推翻）** |
| 信令 | 走既有的 WebSocket 傳 SDP/ICE，只用 host candidates，不需要 STUN/TURN | 區網內沒有 NAT 問題（推論） | 雲端信令伺服器 |
| 資料通道 | axum（REST + WebSocket），訊息封包 `{v, type, id, ts, payload}`，連線時以 `hello` 協商版本 | 標準 Rust 技術，風險低（推論） | — |
| 探索與配對 | QR Code（IP:port + 一次性 128-bit 密鑰 + 憑證指紋）為主，mDNS `_withmi._tcp` 為輔 | macOS 15+ 與 iOS 14+ 都要求本機網路權限，且權限綁定程式碼簽章（[Apple TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy.md)）。Android 17 起改為強制（[Android](https://developer.android.com/privacy/local-network-permission)） | 純 mDNS（遇到 AP 隔離或過濾就會失效） |
| 手機端架構 | **原生殼 + WebView，UI 資源打包在 App 內**（Android 用 WebViewAssetLoader，iOS 用自訂 scheme） | 可以避開 `http://192.168.x.x` 不屬於 secure context 的問題（[Ionic 論壇](https://forum.ionicframework.com/t/camera-access-in-intranet-lan-website/246810)）。WKWebView 發出的流量免本機網路權限提示（[TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy.md)） | 純 PWA：iOS 18.4 以前加到主畫面的 Web App 無法保持螢幕常亮（[WebKit 254545](https://bugs.webkit.org/show_bug.cgi?id=254545)）。Flutter／RN：無法重用 Web UI，還要加原生 WebRTC 外掛 |
| 媒體控制 | Windows 用 **SMTC**（WinRT `GlobalSystemMediaTransportControlsSessionManager`）。macOS 用 **`mediaremote-adapter`**，退路依序為 AppleScript 控 Music／Spotify | 與音源無關，不需要 Spotify 核准。macOS 15.4 起 MediaRemote 不能直接載入（[mediaremote-adapter](https://github.com/ungive/mediaremote-adapter)） | **Spotify Web API（原先假設，已推翻）** |
| 行事曆 | macOS 用 **EventKit**（需完整存取權，[Apple](https://developer.apple.com/documentation/eventkit/accessing-the-event-store.md)）。Windows 用 **ICS 私人網址**；Microsoft Graph 為選配 | EventKit 會彙整 iCloud、Google、Exchange。Windows 本機的 AppointmentStore 需要 MSIX 加受限能力，而且越來越空（推論） | v1.0 不走 Google Calendar OAuth（避開驗證時程） |
| 天氣 | 中央氣象署開放資料（F-C0032-001 等） | 免費，政府資料開放授權可商用，只需註明出處（[CWA](https://www.cwa.gov.tw/V8/C/information.html)、[iThome](https://ithelp.ithome.com.tw/articles/10346749)） | — |
| 股票 | 台股：MIS 端點（約每 5 秒更新，非官方）由各使用者的 Agent 自己輪詢；收盤資料走 TWSE OpenAPI | OpenAPI 只有前一交易日的資料（[TWSE OpenAPI](https://glama.ai/mcp/servers/gqck33kupd)、[tsrtc](https://github.com/Asoul/tsrtc)） | 美股在 v1.0 不做：免費額度太少，Alpha Vantage 每天只有 25 次（[比較](https://orthogonal.info/i-tested-4-free-stock-market-apis-heres-which-one-actually-works-for-side-projects/)） |
| 相簿 | v1.0 讀電腦本機資料夾；v1.x 加 Google Photos **Picker API** | 2025-03-31 起，Library API 不能再讀取整個相簿（[Google](https://developers.google.com/photos/support/updates?authuser=1)） | **整庫讀取 Google Photos（原先假設，已推翻）** |
| AI／Slack／Teams／Notion | v1.0 一律用**視窗投射** | Slack 新的非 Marketplace App 讀訊息被限制為每分鐘 1 次（[Slack](https://docs.slack.dev/changelog/2025/05/29/rate-limit-changes-for-non-marketplace-apps)）。Teams 常被租戶阻擋使用者自行同意（[MS Q&A](https://learn.microsoft.com/en-us/answers/questions/5811737/how-can-i-get-admin-approval-for-some-teams-permis)） | 各家原生 API Widget（延到 v1.x） |
| 觀測 | Sentry（Agent 與手機端），追蹤 crash-free sessions | 業界常引用的門檻是 99.9% 以上（[Flo Health](https://www.casestudies.com/company/sentry/case-study/flo-health-keeps-crash-free-sessions-above-999-with-sentry)） | — |

### 1.2 研究推翻或修正的原先假設

| 原先假設 | 研究結果 | 修正後決策 | 對時程的影響 |
|---|---|---|---|
| 用 webrtc-rs 做串流 | v0.17 凍結功能、有記憶體洩漏，Sans-I/O 版本 2026 Q4 之後才穩定（[webrtc.rs](https://webrtc.rs/blog/2026/01/31/webrtc-v0.17.0-feature-freeze-sansio-shift.html)） | str0m 為首選，Pion sidecar 為備案，P0 做比較測試 | P0 增加約 0.5 人週 |
| Spotify 用官方 API 控制 | 2026-02 起，開發模式要求擁有者是 Premium 且只能有 5 位使用者；擴充配額要求 25 萬 MAU 以上（[Spotify](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide)、[dev.to](https://dev.to/leemartin/the-state-of-spotify-web-api-report-2025-4gh3)） | 改走作業系統媒體控制（SMTC／mediaremote-adapter） | 少掉 OAuth 工作，但 macOS 每次大改版都要預留回歸修復預算 |
| Google Photos 可以輪播整個相簿 | 2025-03-31 移除整庫讀取 scope（[Google](https://developers.google.com/photos/support/updates?authuser=1)） | v1.0 用本機資料夾，v1.x 加 Picker | 移出 v1.0 範圍 |
| 手機最低支援 iOS 13／Android 6 | Xcode 26 只能上傳 iOS 15 以上的版本（[Apple](https://developer.apple.com/xcode/system-requirements)）；Flutter 生態系把 minSdk 拉到 24（[flutter#10470](https://github.com/flutter/packages/pull/10470)） | **iOS 15、Android 7（API 24）**；Android 7–9 的 WebView 停在 Chromium 119／138（[FoneArena](https://www.fonearena.com/blog/409742/google-chrome-android-nougat-support-end.html/amp)、[Android Authority](https://www.androidauthority.com/chrome-dropping-support-android-8-9-3571442)），列為「盡力支援」 | 測試矩陣需要一台 Android 7 實機 |
| macOS 可以直接用 SCK 擷取任意視窗 | 每月重新確認，另有 bypass 警示（[Apple DTS](https://developer.apple.com/forums/thread/765103)） | 一律走 `SCContentSharingPicker`，重開機後可能要重新選取（是否能保留選取未查證） | UX 增加「重新選取視窗」流程 |
| Windows 簽章可以用 Azure 便宜方案 | Artifact Signing 只開放美、加、歐盟、英國的組織，以及美、加的個人（[codenote](https://codenote.net/en/posts/windows-desktop-app-code-signing-distribution-japan-2026/)）；台灣不在名單內（推論） | 採購 OV 憑證（雲端 HSM），或改走 Microsoft Store | 費用增加，詳見第 4 節 |

### 1.3 平台支援矩陣（v1.0）

| 平台 | 最低版本 | 依據／備註 |
|---|---|---|
| macOS（Apple Silicon） | 建議 macOS 14 以上 | `SCContentSharingPicker` 的最低版本未查證；Sunshine 要求 14.2 以上（[Sunshine](https://github.com/LizardByte/Sunshine)）。P0 確認 |
| Windows | Windows 10 1803 以上／11 | WGC 的最低需求（研究背景知識，未查證）；關閉擷取黃框需要 Win11 |
| iOS | 15.0 | Xcode 26 的硬性下限 |
| Android | minSdk 24、targetSdk 36 | 2026-08-31 起，新 App 必須 target API 36（[Google](https://developer.android.com/google/play/requirements/target-sdk)） |

### 1.4 投射傳輸參數與 USB 2.0 頻寬試算（2026-10-28 新增）

**結論：** 舊手機的 USB 2.0（含所有 Lightning iPhone）傳桌面畫面**頻寬足夠，前提是先壓成 H.264**。真正的限制是舊手機的硬體解碼能力與 USB 2.0 的供電，P0 以 0.6 實測確認。

**頻寬試算**（以下數字為試算與估計，以 M0 實測為準）：

| 畫面規格 | 不壓縮 | H.264 壓縮後（估計） | 佔保守頻寬 100 Mbps |
|---|---|---|---|
| 720p 30fps | 664 Mbps ❌ | 2–6 Mbps | 2–6% |
| 1080p 30fps | 1,493 Mbps ❌ | 5–10 Mbps | 5–10% |
| 1080p 60fps | 2,986 Mbps ❌ | 10–20 Mbps | 10–20% |

> 不壓縮＝寬 × 高 × 24 bit × fps。USB 2.0 理論 480 Mbps、扣除協定開銷約 250–320 Mbps，走 ADB／usbmuxd 通道再打折，故以 100 Mbps 作保守估計。桌面內容以靜止文字為主，H.264 平常位元率可能不到 1 Mbps（推論）。

**v1.0 投射參數（P0 量測後可調整）：**

| 參數 | 值 | 理由 |
|---|---|---|
| 編碼 | H.264 Main（必要時 Baseline） | 舊手機硬體解碼支援度最好 |
| 預設規格 | 720p 30fps | 手機只顯示單一視窗，720p 已足夠 |
| 位元率 | VBR，上限 6 Mbps | 頻寬餘裕 15 倍以上，USB 與 Wi-Fi 都穩 |
| 低延遲 | 無 B-frame、intra-refresh 取代週期性 I-frame、編碼器低延遲模式 | 延遲主要來自編碼緩衝，不是傳輸 |
| 畫面靜止 | 停止送幀 | 省手機電力與發熱，常駐裝置必要 |
| 降級順序 | 先降 fps，最後才降解析度 | 投射內容以文字為主，降解析度字會糊 |
| 電腦端編碼 | 只用硬體編碼（VideoToolbox、NVENC／QSV／AMF／MF） | 軟體 x264 在舊電腦上 CPU 負擔過重 |

**連線方式比較：**

| 連線 | 實際頻寬（估計） | 穩定度 |
|---|---|---|
| USB 2.0 | 約 100–300 Mbps | 穩定、不受干擾；供電只保證 500 mA × 5 V = 2.5 W |
| Wi-Fi 4（2.4 GHz，舊手機常見） | 約 30–50 Mbps | 與藍牙、微波爐、鄰近 AP 共用頻段，抖動大 |
| Wi-Fi 5（5 GHz） | 約 100–300 Mbps | 好，但部分舊手機不支援 |

USB 是否從 v1.x 提前到 v1.0 作為穩定方案，依 M0 的 T-19～T-22 數據決定（見第 7 節）。

---

## 2. 分階段工作分解（WBS）：先打掉投射風險，再堆 Widget

**排序邏輯：** P0 只做驗證，用最少的程式碼把「macOS／Windows 擷取 → 編碼 → WebRTC → 最舊手機解碼」整條路打通。P0 通過後，先做 Widget（P2）再把投射產品化（P3），原因有兩個：Widget 是可以最早實際使用的功能，而且 Android 版本一出來就能啟動 Play 的 14 天封閉測試時鐘。投射已經在 P0 驗證過，P3 只剩工程量的風險，不再有可行性的風險。

> 下表所有人週都是**估算值**。依據為研究筆記各模組的估算（例如電腦端合計 24–30 人週、手機殼 3–5 週、投射原型 4–8 週），再依 v1.0 範圍調整。

### 2.1 階段總覽

| 階段 | 人週（估） | 前置相依 | 主要產出物 | 里程碑 |
|---|---|---|---|---|
| P0 技術驗證 spike | 4 | Apple Developer 帳號 | 驗證報告、量測數據、串流技術選型 | M0 Go/No-Go |
| P1 基礎骨架 | 5 | M0 | 可簽章的 Agent、雙平台手機殼、配對與連線 | M1 骨架可連線 |
| P2 CarPlay 介面 + Widget | 11 | M1 | 7 種 Widget、Dashboard、App 格狀頁、版面設定 | M2 Widget MVP |
| P3 視窗投射產品化 | 6 | M0（技術）、M2（UI 容器） | 雙平台投射、視訊卡片、全螢幕投射 | M3 投射 Beta |
| P4 舊機照護／Kiosk | 3 | M2 | 防烙印、電池面板、開機自啟、Demo 模式 | M4 功能凍結 |
| P5 強化 + 公開 Beta | 5 | M4 | Sentry、24 小時浸泡測試、安裝檔、商店素材 | M5 RC |
| P6 上架發佈 | 2 | M5、Play 封閉測試完成 | 雙商店上架、官網下載、v1.0 tag | M6 v1.0 GA |
| **合計** | **36** | | | |

### 2.2 P0 技術驗證 spike（4 人週）

> 所有量測結果統一記錄在專案文件《With Mi M0 測試結果》（repo 內為 `docs/m0-results.md`），已通過且環境未變的項目不重跑。

| 編號 | 工作項目 | 人週（估） | 產出物 |
|---|---|---|---|
| 0.1 | macOS：`SCContentSharingPicker` 選取視窗，用 `sourceRect` 裁切區域，再以 VideoToolbox 做低延遲 H.264 編碼（real-time、無 B-frame）；量測靜止畫面時的送幀數 | 1.0 | Swift／Rust 雛形，以及權限提示的錄影 |
| 0.2 | Windows：WGC 視窗擷取，經 `windows-capture` 編碼器或 MF H.264 MFT 編碼 | 0.75 | Rust 雛形 |
| 0.3 | WebRTC：str0m 與 Pion sidecar 各做一版最小串流，信令走 WebSocket | 1.0 | 選型決策紀錄（ADR） |
| 0.4 | 舊機解碼：Android 7（Chromium 119 WebView）、Android 8／9、iOS 15 WKWebView 接收 720p H.264；**打包資源的 origin 是否算 secure context，以及能否建立 `RTCPeerConnection`**；確認使用硬體解碼 | 0.75 | fps、延遲、機身溫度量測表 |
| 0.5 | 簽章與權限：Tauri hello world 經 Developer ID 簽章與公證，驗證 TCC 及本機網路提示（未簽章時行為會不穩定，[TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy.md)）；`mediaremote-adapter` 能否通過公證 | 0.5 | CI 雛形、公證紀錄 |
| 0.6 | USB 傳輸與供電（2026-10-28 新增）：usbmuxd／adb 隧道吞吐量、WebRTC 走 USB 可行性（ICE-TCP，時間盒半天）、USB 2.0 埠投射 30 分鐘的電量變化、Wi-Fi 頻段對照 | 0.25 | 量測表、USB 是否提前到 v1.0 的建議 |

> 0.6 讓 P0 合計變成約 4.25 人週，仍以 4 週時間盒管理；超出時 0.6 的 WebRTC 走 USB 部分可延到 P3。

**M0 Go/No-Go 門檻：**

| 指標 | Go | No-Go 時的處置 |
|---|---|---|
| 最舊目標機播放 720p | **15 fps 以上**（研究建議的門檻） | 降到 480p，或對該機型改用 MJPEG／WebCodecs over WebSocket 備援 |
| 區網端到端延遲 | 150 ms 以下（區網典型值 50–150 ms，背景知識） | 調整編碼參數；仍不達標時投射只標示「參考用途」 |
| Android 7 WebView 能接收 WebRTC | 可以播放 | 投射功能的最低版本改為 Android 8 以上，Widget 仍支援 Android 7 |
| macOS 擷取流程 | 經 Picker 選取後不再出現 bypass 警示 | 無替代方案，只能接受。UX 改為每次啟動重新選取 |
| str0m 穩定性 | 連續 2 小時無記憶體成長 | 改用 Pion sidecar（CI 加 Go 工具鏈） |
| 手機硬體解碼 | H.264 走硬體解碼 | 記錄實際解碼方式；該機型降級為 480p 或改用備援 |
| USB 隧道頻寬 | 下行 50 Mbps 以上 | USB 只作備援，不提前到 v1.0 |
| USB 供電 | 投射 30 分鐘電量不下降 | P4 電池面板加「改接充電埠或獨立充電器」提示 |

### 2.3 P1 基礎骨架（5 人週）

| 編號 | 工作項目 | 人週（估） |
|---|---|---|
| 1.1 | Monorepo 結構、Tauri 外殼、系統匣、開機自啟、設定儲存 | 1.0 |
| 1.2 | axum WebSocket 伺服器、訊息封包與 schema 版本協商（`hello`） | 0.75 |
| 1.3 | QR 配對（一次性密鑰約 2 分鐘失效，換發長效 token）、憑證指紋 pinning、mDNS 廣播、本機網路權限引導頁 | 1.0 |
| 1.4 | Android 殼：Kotlin + WebView、WebViewAssetLoader、`keepScreenOn`、Android 15 edge-to-edge insets（[Android 15](https://developer.android.com/about/versions/15/behavior-changes-15)）、`onRenderProcessGone` 時重建 WebView | 0.75 |
| 1.5 | iOS 殼：Swift + WKWebView、`isIdleTimerDisabled`、`NSLocalNetworkUsageDescription`／`NSBonjourServices` | 0.5 |
| 1.6 | 重連狀態機：心跳、指數退避加 jitter、IP 變更後重新解析、AP 隔離偵測與提示 | 0.5 |
| 1.7 | CI：GitHub Actions 的 macOS／Windows 矩陣、簽章 secrets、updater 金鑰、Android／iOS 建置 job | 0.5 |

**M1 驗收：** 經簽章的 Agent 用 QR 與 Android／iOS 各一台配對成功；拔掉 Wi-Fi 30 秒再恢復後自動重連；CI 能從 tag 產出經簽章的 macOS 安裝檔。

### 2.4 P2 CarPlay 介面 + Widget（11 人週）

| 編號 | 工作項目 | 人週（估） | 備註 |
|---|---|---|---|
| 2.1 | 設計系統：深色主題、左側 Dock（觸控目標 76 dp 以上，[Android for Cars](https://developers.google.cn/cars/design/android-auto/design-system/sizing?hl=en)）、5 種卡片模板（數值、清單、媒體、視訊、時鐘） | 1.5 | 參考 CarPlay HIG：重要內容放上半部，可互動與不可互動元素用不同顏色（[Apple HIG](https://developer.apple.com/design/human-interface-guidelines/carplay.md)） |
| 2.2 | Dashboard 1 大 2 小卡片、App 格狀頁、全螢幕 Widget、頁面導覽 | 1.5 | Android 7–9 WebView 是凍結版本，以 ES2020 加 CSS Grid 為基準 |
| 2.3 | 電腦端版面設定（**簡化版**：每個卡槽選擇 Widget 與排序，不做自由拖放） | 2.0 | 研究估計完整拖放需要 3–4 週，v1.0 先縮減 |
| 2.4 | 時鐘＋天氣（CWA，Agent 端快取 10–30 分鐘） | 0.75 | 需註明資料來源 |
| 2.5 | 系統監控（sysinfo、macmon、PDH、NVML；AMD／Intel 的 GPU 溫度顯示 N/A） | 1.5 | macmon 用的是私有 API，可能隨 macOS 更新失效 |
| 2.6 | 媒體控制（SMTC；mediaremote-adapter，啟動時先跑 `test`；AppleScript 退路；專輯封面傳輸） | 1.5 | macOS 需要 Automation 授權 |
| 2.7 | 行事曆（EventKit；ICS 網址） | 1.0 | TCC 提示只會出現在已簽章的 bundle |
| 2.8 | 台股（MIS 每 5–10 秒輪詢；收盤資料） | 0.5 | |
| 2.9 | 相簿（本機資料夾輪播） | 0.5 | |
| — | 小計 | 10.75 ≈ 11 | 含 zh-Hant 文案 |

**M2 驗收：** 7 種 Widget 在 3 台測試機上連續運作 8 小時；Agent 閒置時 CPU 低於 2%、RAM 低於 150 MB（以 Desko 的「1% 以下、100 MB 以下」為基準，再加上 Tauri 本身的開銷，[Desko](https://github.com/typewriter03/Desko/wiki)）；Android 內測版上傳到 Play 封閉測試軌道。

### 2.5 P3 視窗投射產品化（6 人週）

| 編號 | 工作項目 | 人週（估） |
|---|---|---|
| 3.1 | macOS 擷取模組產品化：Picker、重新選取 UX、視窗關閉與縮小處理、HiDPI | 1.25 |
| 3.2 | Windows 擷取模組產品化：GPU 編碼器備援順序（NVENC、AMF、QSV、MF、軟體編碼） | 1.25 |
| 3.3 | WebRTC 管線：ICE restart、重連、依網路調整位元率、依機型分級（720p30／720p15／480p）；降級時先降 fps 再降解析度；畫面靜止時停送幀 | 1.5 |
| 3.4 | 手機端：視訊卡片（嵌入 Dashboard 大卡）與全螢幕投射 | 0.5 |
| 3.5 | macOS「螢幕錄製」權限引導與失敗時的提示 | 0.5 |
| 3.6 | 跨 GPU 廠商、多螢幕、HiDPI 測試 | 1.0 |

**M3 驗收：** 在 macOS 與 Windows 各投射 1 個視窗到最舊目標機，連續 2 小時不中斷；電腦休眠喚醒後 10 秒內自動恢復；投射期間 Agent 的 CPU 不超過 M0 訂下的預算。

### 2.6 P4 舊機照護／Kiosk（3 人週）

| 編號 | 工作項目 | 人週（估） |
|---|---|---|
| 4.1 | 防烙印：每 2–5 分鐘整體位移 ±2–8 px、閒置時調暗 Dock、夜間排程（作法參考 MSI OLED Care，[MSI](https://us.msi.com/blog/how-msi-oled-care-prevents-oled-from-burn-in)） | 0.5 |
| 4.2 | 電池面板：電量與溫度，超過 40 °C 警告；依品牌引導開啟充電上限（Samsung 85%／80%，[Samsung](https://www.samsung.com/uk/support/mobile-devices/galaxy-battery-protection-feature-in-one-ui-6-1)；iPhone 15 以上才有充電上限，[Apple](https://support.apple.com/108055)）；接 USB 時電量持續下降則提示改接充電埠（依 M0 T-22 結果） | 0.75 |
| 4.3 | Android「Dashboard 模式」：設為 Home launcher 以達成開機自啟；OEM 省電殺程序的設定說明；Android 15 開機時 FGS 的限制 | 0.75 |
| 4.4 | iOS：引導式存取（Guided Access）設定說明、「點一下恢復」的重連畫面 | 0.25 |
| 4.5 | **Demo 模式**（不連電腦也能用範例資料展示）：這是應對 App Review 4.2／2.1 的主要準備 | 0.75 |

### 2.7 P5 強化 + 公開 Beta（5 人週）

| 編號 | 工作項目 | 人週（估） |
|---|---|---|
| 5.1 | Sentry 整合（Rust、JS、Kotlin、Swift） | 0.5 |
| 5.2 | 故障注入腳本（斷 Wi-Fi、電腦休眠、Agent 重啟、IP 變更），以及測試矩陣上的 24 小時浸泡測試 | 1.5 |
| 5.3 | 舊機效能調校（記憶體、重繪、WebRTC 解碼溫度） | 1.0 |
| 5.4 | NSIS／MSI 安裝檔、Windows OV 簽章、最終公證、updater 上線 | 0.5 |
| 5.5 | 隱私權政策、商店文案與截圖、Demo 影片、zh-Hant-TW 在地化 | 0.75 |
| 5.6 | Beta 回饋修正 | 0.75 |

**M5 RC 驗收：** 達到第 5 節所有 v1.0 指標的 Beta 門檻；沒有 P0／P1 等級的未結 bug。

### 2.8 P6 上架發佈（2 人週）

送審、回覆審查意見、處理 1–2 輪退件、官網與 GitHub Release、v1.0 tag、上架後 72 小時密集監看 Sentry。

---

## 3. 甘特式時程表：全職 37 週、兼職 57–74 週

**圖例：** █ 開發中、○ 春節停工週、◆ 里程碑、░ 前置準備（招募、送件）、▒ 外部等待（不占用開發人力）、★ 關鍵路徑。週次以 **W1 = 2026-11-02（週一）** 起算。2027 年春節（2/6）那一週列為停工。所有日期都是**估算**。

### 3.1 情境 A：全職 1 人（36 人週，日曆約 37 週）

| 工作包 | 26/11 | 26/12 | 27/01 | 27/02 | 27/03 | 27/04 | 27/05 | 27/06 | 27/07 |
|---|---|---|---|---|---|---|---|---|---|
| 週次 | W1–5 | W6–9 | W10–13 | W14–17 | W18–22 | W23–26 | W27–31 | W32–35 | W36–37 |
| ★P0 技術驗證 spike | ████· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ·· |
| ★P1 基礎骨架 | ····█ | ████ | ···· | ···· | ····· | ···· | ····· | ···· | ·· |
| ★P2 CarPlay 介面＋Widget | ····· | ···· | ████ | █○██ | ████· | ···· | ····· | ···· | ·· |
| ★P3 視窗投射產品化 | ····· | ···· | ···· | ···· | ····█ | ████ | █···· | ···· | ·· |
| P4 舊機照護／Kiosk | ····· | ···· | ···· | ···· | ····· | ···· | ·███· | ···· | ·· |
| ★P5 強化＋公開 Beta | ····· | ···· | ···· | ···· | ····· | ···· | ····█ | ████ | ·· |
| ★P6 上架發佈 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ██ |
| 里程碑 M0–M6 | ···◆· | ···◆ | ···· | ···· | ···◆· | ···· | ◆··◆· | ···◆ | ·◆ |
| Apple Developer 註冊 | ▒···· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ·· |
| Windows OV 憑證採購與驗證 | ····· | ···▒ | ▒▒▒· | ···· | ····· | ···· | ····· | ···· | ·· |
| Play 招募 12 人＋封閉測試 | ····· | ···· | ···· | ··░░ | ░▒▒▒· | ···· | ····· | ···· | ·· |
| Play 正式版存取申請 | ····· | ···· | ···· | ···· | ····▒ | ▒··· | ····· | ···· | ·· |
| TestFlight 外部首審 | ····· | ···· | ···· | ···· | ····· | ···· | ····▒ | ···· | ·· |
| App Store 審查＋4.2 緩衝 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ▒▒ |

| 里程碑 | 週次 | 預定日期（估） | 判定內容 |
|---|---|---|---|
| M0 Go/No-Go | W4 | 2026-11-27 | 投射與舊機解碼的可行性 |
| M1 骨架可連線 | W9 | 2027-01-01 | 配對、重連、簽章 CI |
| M2 Widget MVP | W21 | 2027-03-26 | 7 種 Widget 運作 8 小時 |
| M3 投射 Beta | W27 | 2027-05-07 | 雙平台投射連續 2 小時 |
| M4 功能凍結 | W30 | 2027-05-28 | 之後不再加功能 |
| M5 RC | W35 | 2027-07-02 | 達到 Beta 門檻 |
| M6 v1.0 GA | W37 | 2027-07-16 | 雙商店上架 |

### 3.2 情境 B：兼職 1 人（1.5 倍，日曆約 57 週）

| 工作包 | 26/11 | 26/12 | 27/01 | 27/02 | 27/03 | 27/04 | 27/05 | 27/06 | 27/07 | 27/08 | 27/09 | 27/10 | 27/11 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 週次 | W1–5 | W6–9 | W10–13 | W14–17 | W18–22 | W23–26 | W27–31 | W32–35 | W36–39 | W40–44 | W45–48 | W49–52 | W53–57 |
| ★P0 技術驗證 spike | █████ | █··· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ····· | ···· | ···· | ····· |
| ★P1 基礎骨架 | ····· | ·███ | ████ | █○·· | ····· | ···· | ····· | ···· | ···· | ····· | ···· | ···· | ····· |
| ★P2 CarPlay 介面＋Widget | ····· | ···· | ···· | ··██ | █████ | ████ | █████ | █··· | ···· | ····· | ···· | ···· | ····· |
| ★P3 視窗投射產品化 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ·███ | ████ | ██··· | ···· | ···· | ····· |
| P4 舊機照護／Kiosk | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ··███ | ██·· | ···· | ····· |
| ★P5 強化＋公開 Beta | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ····· | ··██ | ████ | ██··· |
| ★P6 上架發佈 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ····· | ···· | ···· | ··███ |
| 里程碑 M0–M6 | ····· | ◆··· | ···· | ◆··· | ····· | ···· | ····· | ◆··· | ···· | ·◆··· | ·◆·· | ···· | ·◆··◆ |
| Apple Developer 註冊 | ▒···· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ····· | ···· | ···· | ····· |
| Windows OV 憑證 | ····· | ···· | ···· | ▒▒▒▒ | ····· | ···· | ····· | ···· | ···· | ····· | ···· | ···· | ····· |
| Play 招募＋封閉測試 | ····· | ···· | ···· | ···· | ····· | ···░ | ░░▒▒▒ | ···· | ···· | ····· | ···· | ···· | ····· |
| Play 正式版存取申請 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ▒▒·· | ···· | ····· | ···· | ···· | ····· |
| TestFlight 外部首審 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ····· | ·▒·· | ···· | ····· |
| App Store 審查＋4.2 緩衝 | ····· | ···· | ···· | ···· | ····· | ···· | ····· | ···· | ···· | ····· | ···· | ···· | ··▒▒▒ |

### 3.3 兩種兼職倍率的里程碑對照

| 里程碑 | 全職（W／日期） | 兼職 1.5 倍（W／日期） | 兼職 2 倍（W／日期） |
|---|---|---|---|
| M0 Go/No-Go | W4／2026-11-27 | W6／2026-12-11 | W8／2026-12-25 |
| M1 骨架可連線 | W9／2027-01-01 | W14／2027-02-05 | W19／2027-03-12 |
| M2 Widget MVP | W21／2027-03-26 | W32／2027-06-11 | W41／2027-08-13 |
| M3 投射 Beta | W27／2027-05-07 | W41／2027-08-13 | W53／2027-11-05 |
| M4 功能凍結 | W30／2027-05-28 | W46／2027-09-17 | W59／2027-12-17 |
| M5 RC | W35／2027-07-02 | W54／2027-11-12 | W70／2028-03-03 |
| **M6 v1.0 GA** | **W37／2027-07-16** | **W57／2027-12-03** | **W74／2028-03-31** |

2 倍情境除了 2027 年春節，也扣掉 2028 年春節週（W65）。外部等待項目的相對位置不變：Play 封閉測試在 M2 前約 5 週啟動，TestFlight 在 P5 第一週送審，App Store 在 P6 送審。

### 3.4 關鍵路徑與浮時

- **關鍵路徑：** P0 → P1（配對與重連）→ P2（卡片容器、Widget）→ P3（投射）→ P5（浸泡測試、簽章）→ P6（App Store 審查）。只要其中任何一段延誤，GA 就會跟著延後。
- **有浮時的項目：** Play 封閉測試（全職情境 W21 就跑完，到 W36 才需要，約 15 週浮時）、Windows OV 憑證（W12 前備妥即可，P5 才用到）、P4（必要時可以把 4.3／4.4 移到 v1.x，換回 1 週）。
- **最大的不確定性：** 研究指出投射工程量「可能加倍」。如果 P3 從 6 人週膨脹到 10–12 人週，全職情境的 GA 會延到約 2027-08 中至 2027-09 初（估算）。

---

## 4. 外部固定時程與費用：越早啟動越好

| 項目 | 費用 | 固定時程／限制 | 台灣適用性與決策 | 啟動時點 |
|---|---|---|---|---|
| Apple Developer Program | **US$99／年**（[Tauri](https://tauri.app/distribute/sign/macos)） | 免費帳號**不能公證**；Developer ID Application 憑證只有 Account Holder 能建立。2026-04-28 起必須用 Xcode 26 送審（[次級來源](https://theflutterk.it.com/blog/flutter-deployment-2026-play-store-app-store-checklist)） | 個人帳號可用。macOS Agent 與 iOS App 共用同一帳號 | **W1**（P0 驗證 TCC 就需要簽章） |
| Windows：Azure Artifact Signing | 約 US$9.99／月 | 只開放美、加、歐盟、英國的組織，以及美、加的個人（[codenote](https://codenote.net/en/posts/windows-desktop-app-code-signing-distribution-japan-2026/)） | **台灣應不適用**（推論，需查 [MS Q&A](https://learn.microsoft.com/en-us/answers/questions/2243504/trusted-signing-for-other-countries)） | 不採用 |
| Windows：OV 憑證 | Sectigo 約 **US$536／年起**、DigiCert US$696／年（[codenote](https://codenote.net/en/posts/windows-desktop-app-code-signing-distribution-japan-2026/)），另加雲端 HSM 簽章費 | 私鑰必須放在 FIPS 140-2 L2 硬體上，CI 不能用 `.pfx`；2026-03-01 起效期上限約 460 天 | **v1.0 採用**。個人身分驗證所需的文件與時程**未查證**，預留 4 週 | W9 起詢價與驗證 |
| Windows：EV 憑證 | DigiCert US$972／年 | 2024 年起不再立即取得 SmartScreen 信譽（[ToDesktop](https://www.todesktop.com/blog/posts/windows-apps-psa-ev-certs-do-not-grant-immediate-reputation-anymore)） | 不划算，不採用 | — |
| Windows：Microsoft Store（MSIX） | 免買憑證；註冊費**未查證** | Microsoft 重新簽章，可避開 SmartScreen 下載警告；需要通過 Store 審查；Tauri 是否支援 MSIX **未查證** | v1.x 評估作為第二通路 | v1.x |
| SmartScreen 信譽 | — | OV 與 EV 都靠下載量累積，**每個新的檔案雜湊都從零開始**；2026-03 中繼 CA 輪替曾造成大量警告（[codenote](https://codenote.net/en/posts/windows-desktop-app-code-signing-distribution-japan-2026/)） | 早期使用者一定會看到警告，安裝說明要附圖解 | P5 |
| Google Play 個人帳號 | 註冊費**未查證**（研究未取得） | 2023-11-13 之後建立的個人帳號：**12 位以上測試者連續加入 14 天**才能申請正式版（[Google](https://support.google.com/googleplay/android-developer/answer/14151465?hl=en)）；有獨立開發者實測約 15 天才核准，招募也不容易（[Level Up Coding](https://levelup.gitconnected.com/the-12-tester-tax-google-plays-closed-testing-rule-is-quietly-killing-solo-devs-2cea83c2e338)） | **先招募 15–20 位測試者**（留緩衝） | M2 前約 5 週開始招募 |
| Google Play target SDK | — | 2026-08-31 起新 App 必須 target **API 36**，可申請延到 11-01（[Google](https://developer.android.com/google/play/requirements/target-sdk)） | minSdk 24 + targetSdk 36 | P1 |
| TestFlight | 含在 Apple 年費內 | 第一個外部測試版要經過 App Review；每個 build **90 天後過期**；內部 100 人、外部 10,000 人（[Apple](https://developer.apple.com/help/app-store-connect/test-a-beta-version/overview-of-testflight/)） | P5 第一週送審 | P5 |
| App Store 審查 4.2 | — | 只是重新包裝網站的 App 會被以 4.2 退件（[MobiLoud](https://www.mobiloud.com/blog/app-store-review-guidelines-webview-wrapper)）；同類的 spacedesk 有上架先例（[App Store](https://apps.apple.com/us/app/-/id1069217220)） | 預留 **1–2 輪退件 × 每輪 1–3 天**（推論），排程上保留 2 週；Demo 模式加上 Demo 影片 | P6 |
| Google OAuth 驗證 | 免費 | 行事曆屬於敏感 scope：未驗證時上限 100 位使用者，Testing 狀態的 refresh token **7 天就失效**（[Google](https://support.google.com/cloud/answer/7454865?hl=en)、[Google](https://developers.google.com/health/setup)）；驗證期約 4–6 週（**未查證**） | **v1.0 避開**（用 EventKit 或 ICS）；v1.x 加 Google 行事曆或 Photos Picker 時再送件 | v1.x 開工前 6 週 |
| 中央氣象署 API | 免費 | 需要授權碼；沒有公開的配額 | 註明出處；v1.0 讓 Agent 內建 key 並做快取，或由使用者自行貼上 key（P2 決定） | P2 |

**第一年現金支出估算：** Apple US$99 + OV 憑證約 US$536–696 + 雲端 HSM 簽章費（未查證）+ Play 註冊費（未查證），合計約 **US$650–800 起**（估算）。

---

## 5. 「可正常操作」v1.0 驗收標準

| 類別 | 指標 | Beta 門檻（M5） | v1.0 門檻（M6） | 量測方式 |
|---|---|---|---|---|
| 穩定性 | Crash-free sessions（Agent 與手機） | 99.5% 以上 | **99.9% 以上**（業界案例水準，[Flo Health](https://www.casestudies.com/company/sentry/case-study/flo-health-keeps-crash-free-sessions-above-999-with-sentry)、[Delivery Hero](https://www.casestudies.com/company/sentry/case-study/delivery-hero-cuts-mttd-to-2-hours-and-keeps-9995-crash-free-sessions-with-sentry)） | Sentry release health |
| 浸泡 | 最舊目標機連續運作 | 8 小時 | **24 小時**，WebView 不崩潰，記憶體成長低於 10%（門檻為估算） | 浸泡測試腳本與記錄 |
| 重連 | Wi-Fi 中斷、電腦休眠喚醒、Agent 重啟、DHCP 換 IP | 30 秒內 | **10 秒內**自動恢復，不需要使用者操作 | 故障注入腳本，每種情境 20 次 |
| 首次配對 | 從安裝到看到 Dashboard | 5 分鐘內 | **3 分鐘內**（估算目標） | 5 位未接觸過的使用者實測 |
| Agent 資源 | 閒置 CPU／RAM | 3% 以下／200 MB 以下 | **2% 以下／150 MB 以下** | 以 Desko 的 1%／100 MB 為基準，加 Tauri 開銷（[Desko](https://github.com/typewriter03/Desko/wiki)） |
| 投射品質 | 最舊目標機 fps | 15 fps 以上（720p 或 480p） | 15 fps 以上，中階機 **30 fps** | 手機端 `getStats()` |
| 投射延遲 | 端到端 | 200 ms 以下 | **150 ms 以下**（區網典型值，背景知識） | 碼錶或時間戳疊加 |
| Widget 新鮮度 | 系統監控更新週期／媒體狀態延遲 | 2 秒以內／2 秒以內 | **1 秒以內／1 秒以內**（估算目標） | 時間戳比對 |
| 熱管理 | 手機電池溫度 | 有記錄 | 超過 **40 °C** 時警告並自動降低投射畫質（社群做法，[openHAB](https://community.openhab.org/t/wallmount-tablet-battery-handling-always-100-charged-or-maintain-battery-at-a-certain-level/157486)） | 電池 API |
| 安全 | 未配對的裝置 | 拒絕連線 | 拒絕連線；配對密鑰 2 分鐘失效；只在區網運作 | 滲透測試清單 |
| 平台覆蓋 | 測試矩陣 | Android 8、iOS 16、macOS、Windows 各 1 台 | Android 7／9／12 以上、iOS 15／16／18／26、macOS 14 以上、Windows 10／11 全部通過冒煙測試 | 測試紀錄 |
| 發佈 | 安裝檔 | 已簽章 | macOS 已公證；Windows 有 OV 簽章；auto-update 能從 v0.9 升到 v1.0 | 實際安裝驗證 |
| 商店 | 上架狀態 | TestFlight 與 Play 封閉測試 | App Store 與 Google Play 正式上架 | — |

---

## 6. 風險登記表

| # | 風險 | 機率 | 衝擊 | 對策 | 觸發條件 |
|---|---|---|---|---|---|
| R1 | 舊機 WebView 解碼不足（Android 7 的 Chromium 119、低階 SoC） | 中高 | 高 | P0 實機量測；依機型分級畫質；以 MJPEG／WebCodecs 備援；投射的最低版本可以和 Widget 分開訂 | M0 時最舊機低於 15 fps |
| R2 | str0m 不穩定或 API 變動 | 中 | 高 | 保留 Pion sidecar 備案（約 1.5–2 週可切換，筆記估算） | 2 小時浸泡出現記憶體成長，或 ICE 失敗率超過 5% |
| R3 | macOS 擷取權限 UX（每月確認、重開機後要重新選取） | 高 | 中 | 一律用 `SCContentSharingPicker`；引導頁加上「重新選取」一鍵流程 | Beta 回饋中超過 20% 抱怨權限 |
| R4 | `mediaremote-adapter` 被 macOS 更新打掉 | 中 | 中 | 啟動時跑 `test`，失敗就自動退回 AppleScript；每次 macOS 大改版預留 1 週回歸 | `test` 失敗，或 macOS 新 beta 發布 |
| R5 | macmon（IOReport 私有 API）失效 | 中 | 低 | GPU 與溫度欄位降級顯示 N/A，不影響其他欄位 | macOS 26.x 更新後讀值為 0 |
| R6 | 投射工程量超出預估（研究指出可能加倍） | 中高 | 高 | P3 設定時間盒；超出時把 HiDPI 與多螢幕優化移到 v1.x，GA 只保證單螢幕 | P3 第 4 週仍未達到 M3 條件 |
| R7 | App Store 以 4.2／2.1 退件 | 中 | 中 | Demo 模式、Demo 影片、審查備註說明需要搭配 Agent；以 spacedesk 為先例 | 收到退件信 |
| R8 | Play 封閉測試招募不到 12 人或中途退出 | 中 | 中 | 招募 15–20 人；提早 5 週啟動；必要時使用付費測試服務（約 US$20／25 人） | 第 7 天時仍在線的測試者少於 12 人 |
| R9 | Windows OV 憑證身分驗證卡關 | 中 | 中 | W9 就啟動；備案是先以未簽章 Beta 加圖解說明，或改走 Microsoft Store | 申請 4 週後仍未核發 |
| R10 | SmartScreen 警告導致轉換率低 | 高 | 中 | 安裝說明附圖解；累積下載量；v1.x 上 Microsoft Store | Windows 安裝完成率低於 60% |
| R11 | 網路 AP 隔離（公司或旅館 Wi-Fi） | 中 | 中 | 偵測連線逾時並顯示說明；v1.x 提供 USB 網路共享或 adb reverse | QR 中的 IP 連線逾時 |
| R12 | 舊機電池膨脹（24 小時插電） | 中 | 高（安全） | 電池面板、40 °C 警告、品牌充電上限引導、智慧插座建議；文案說明 App 本身無法停止充電 | 溫度持續超過 40 °C，或長時間停在 100% |
| R13 | Android OEM 省電機制殺掉程序（小米、OPPO 等） | 高 | 中 | Home launcher 模式；各品牌設定圖解；重連 UX | Sentry 記錄到異常背景終止 |
| R14 | 兼職投入不足，日曆時間超過 2 倍 | 中高 | 高 | 每個 Phase 結束時重估；P4 與部分 Widget 可移到 v1.x；先守住 M0 與 M3 | 連續 3 週投入少於計畫的 60% |
| R15 | 台股 MIS 非官方端點被封鎖或改版 | 中 | 低 | 由各使用者自行輪詢以分散負載；改版時退回收盤資料 | HTTP 錯誤率升高或回傳格式改變 |
| R16 | Updater 私鑰或 Apple 憑證遺失 | 低 | 極高 | 金鑰放在密碼管理器並做離線備份；CI secrets 文件化 | — |
| R17 | Android 17 本機網路權限強制 | 中（約 1 年內） | 中 | P1 就先實作權限引導流程；NsdManager 系統挑選器路徑（[Android](https://developer.android.com/privacy/local-network-permission)） | Play 要求 target SDK 37 |
| R18 | USB 2.0 埠供電不足（規格保證 2.5 W），手機投射時電量持續下降 | 中 | 中 | M0 T-22 實測；Agent 監看電量趨勢，下降時提示改接充電埠或獨立充電器；畫面靜止停送幀以降低功耗 | 接 USB 投射時每小時電量下降超過 5%（門檻為估算） |

---

## 7. 範圍界定：v1.0 必做 vs 延後到 v1.x

**競品對範圍的影響：** Desko 用 Python Agent 加手機瀏覽器提供 5 種場景，完整功能只在 Windows 上，沒有身分驗證，採非商用授權，僅 15 個 commit（[Desko](https://github.com/typewriter03/Desko/wiki)）。這表示**光有 Widget 層不構成護城河**。Deskreen 能把單一視窗投射到瀏覽器，但沒有 Widget，而且採 AGPL 授權，**程式碼不能拿來用**（[Deskreen](https://cdn.jsdelivr.net/gh/pavlobu/deskreen@master/README.md)）。With Mi 的差異化在於「Widget + 投射」整合、macOS 與 Windows 對等、舊機照護，以及 CarPlay 式介面。所以這四項在 v1.0 都不能砍，可以延後的只有個別資料源與進階互動。

| 功能 | v1.0 | v1.x | 理由 |
|---|---|---|---|
| Tauri Agent（macOS Apple Silicon + Windows）、系統匣、自動更新 | ✅ | | 基礎 |
| QR 配對 + mDNS + 重連 | ✅ | | 基礎 |
| Android／iOS 原生殼 + WebView | ✅ | | 基礎 |
| CarPlay 介面：Dock、Dashboard 1 大 2 小、App 格狀頁、全螢幕 Widget | ✅ | | 差異化 |
| 版面設定（卡槽選擇與排序） | ✅ | 自由拖放編輯器 | 省下 1–2 人週 |
| Widget：時鐘、天氣（CWA）、系統監控、媒體控制、行事曆（EventKit／ICS）、台股、本機相簿 | ✅ | | 不需要第三方審核 |
| 視窗投射（看得到，不能操作） | ✅ | | 差異化，也同時涵蓋 AI、Slack、Teams、Notion |
| 觸控回傳（點擊轉送到電腦） | | ✅ | 每個平台約 1 週；macOS 需要輔助使用權限 |
| 防烙印、電池面板、Demo 模式 | ✅ | | 舊機照護是差異化，Demo 模式是審查需要 |
| Android Home launcher 開機自啟 | ✅ | Device Owner 完整 Lock Task | 後者需要 adb 設定，屬進階 |
| Microsoft Graph 行事曆／To Do | | ✅ | 需要 OAuth 與 Entra 註冊 |
| Google 行事曆、Google Photos Picker | | ✅ | 需要 OAuth 驗證，約 4–6 週（未查證） |
| Todoist／Notion Widget | | ✅ | 可用個人 token，非核心 |
| 美股報價 | | ✅ | 免費額度太少 |
| Slack／Teams 原生 Widget | | ✅（或不做） | API 限制或需要租戶核准 |
| AI 原生聊天 Widget（BYOK） | | ✅ | v1.0 用投射取代 |
| IP 攝影機（go2rtc sidecar） | | ✅ | 研究將其列為與投射同等級的高風險項目（[go2rtc](https://github.com/AlexxIT/go2rtc)） |
| 智慧插座充電循環 | | ✅ | v1.0 只提供建議 |
| USB 連線（adb reverse／usbmuxd） | 待 M0 決定 | ✅ | 原列 v1.x 進階模式；USB 比 Wi-Fi 穩定（見 1.4），若 M0 T-19～T-21 顯示 USB 投射可行且明顯優於 Wi-Fi，P3 評估提前到 v1.0 |
| 多手機同時連線、Pro 解鎖（一次買斷約 US$10–15） | | ✅ | 業界常見模式（[Fully Kiosk](https://www.fully-kiosk.com/docs/en/legal/fully-plus-license)） |
| Microsoft Store 通路 | | ✅ | 待確認 MSIX 支援 |

---

## 結論

這份規劃最重要的判斷是：**With Mi 的成敗在第 4 週（全職）或第 6–8 週（兼職）就能看出來**。M0 量到的最舊機 fps 和延遲，會直接決定投射的最低支援版本，以及 P3 的實際工程量。因此 M0 之前不應該投入任何介面工作，M0 之後也不該再回頭質疑整體架構。外部時程看似瑣碎，實際上會卡住 GA：Apple 帳號在第 1 週就要辦好（P0 驗證權限必須用已簽章的版本），Play 測試者要在 Widget MVP 之前就招募完成，Windows 憑證要在 Beta 前兩個月申請。

對兼職情境來說，比「1.5 倍還是 2 倍」更實際的管理方式，是每個 Phase 結束時依實際投入重新估算一次，並且先決定好可以砍的順序：P4 的 Kiosk 說明 → 部分 Widget → HiDPI 與多螢幕優化。這三項最多可以換回約 3 人週，而且不影響差異化核心（Widget + 投射 + 雙平台 + CarPlay 介面）。

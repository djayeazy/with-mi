# M3 視窗投射 Beta 驗收報告

> 狀態：**計畫**（2026-11-11 起）。分支 `feature/p3-projection`（從 main cde58e0 開出，M2 的 PR #3、#4、#5 已合併）。
> 規格：`docs/prompts/M1-M6-dispatch.md`「M3」。參考：`docs/m0-report.md`（投射量測）、`docs/adr/0001-webrtc-stack.md`（str0m）。
> 原則：只採用量測數據，每項附原始 log 路徑。M0 的 `spikes/` 只當參考，正式模組重寫。

## 1. 驗收門檻

| 指標 | 條件 | 現況 | 判定 |
|---|---|---|---|
| 連續投射 | macOS 與 Windows 各投射 1 個視窗到最舊目標機，連續 2 小時不中斷 | — | — |
| 休眠恢復 | 電腦休眠喚醒後 10 秒內自動恢復投射，自動腳本 10 次 | — | — |
| 畫質 | 各機型達到 M0 的分級 fps（iPhone XS Max：720p30 實測 29.7 fps） | — | — |
| 資源 | 投射期間 Agent CPU 不超過 M0 預算（str0m 傳送端平均 1.95%，另加擷取與硬體編碼） | — | — |
| 時間盒 | 第 4 週仍未達標就停下回報，建議 HiDPI 與多螢幕移到 v1.x | 第 1 週 | — |

## 2. 現況盤點（11-11）

- 產品程式裡還沒有 WebRTC：手機與 Agent 之間只有 WebSocket（握手、`ui`、`widget_action`）。
- M0 雛形可參考：
  - `spikes/webrtc-str0m`：str0m 0.6 傳送端（約 940 行），含 H.264 AU 切分修正（977420b）。
  - `spikes/mac-capture`：Swift，SCContentSharingPicker＋VideoToolbox，T-14 完整鏈 119 ms／27.5 fps。
  - `spikes/shared-web`：網頁端 RTCPeerConnection 與 D-09 橋接。
  - `spikes/win-capture`：**空的**，Windows 擷取沒有雛形（M0 依 D-13 延後）。
- M0 留下的待辦：
  - 靜止畫面時不送關鍵幀（T-18），要補定期關鍵幀或回應 PLI。
  - str0m 沒開 BWE（頻寬估計），較差的 Wi-Fi 下要評估。
  - `.accessory` App 自己叫 Picker 不會出現，要由使用者在視窗或選單操作後才叫。

## 2.1 進度（11-23）

> 模擬器測投射要用 `-no-window`：有視窗時 API 36 強制軟體繪圖，qemu 吃滿 CPU，測試檔與合成畫面都只剩約 10 fps（不是傳送端問題，log 留本機不列入）。

| 項目 | 狀態 | 驗證 |
|---|---|---|
| 協定 `cast` 信令 | ✅ | Rust、Swift、Kotlin fixtures 一致 |
| Agent 傳送端（str0m 0.24.1 rust-crypto、ice-lite、測試檔來源） | ✅ 模擬器 | 單元測試 27、clippy |
| 手機網頁播放＋原生層轉送（iOS、Android） | ✅ Android 模擬器；iOS 只編譯 | Android 16 模擬器播 M0 測試畫面（`artifacts/pattern-720p30.h264`）：1280×720、fps 30～31、掉幀 0、掉包 0、jitter 1 ms（75 秒，15 筆遙測）；離開投射頁 5 秒後送 `stop`，Agent 收掉連線，再進來重新連上。`logs/T-M3/cast-emu-20261123-185303.{summary,log}`、`docs/screenshots/m3-emu-cast.png` |
| macOS 硬體編碼（VideoToolbox，Rust objc2） | ✅ 合成畫面 | Android 模擬器（`-no-window`）90 秒：1280×720、fps 29～30、掉幀 0、掉包 0、jitter 0 ms；Agent CPU 中位 2.0%（含合成畫圖）。對照組測試檔同條件 fps 30～32、Agent 0.4%。`logs/T-M3/cast-synth-20261123-192511.*`、`cast-file-20261123-192326.*`、`docs/screenshots/m3-emu-synth.png` |
| macOS 視窗擷取（ScreenCaptureKit＋Picker） | ✅ 模擬器（H-27） | 11-30 Wei 從選單列選視窗（播放影片），120 秒：1280×720、fps 25～31（中位 29）、掉幀 3、掉包 0、jitter 1 ms；With Mi CPU 中位 7.1%（**debug 版**）。重新選取換 5 次視窗正常。`logs/T-M3/cast-mac-20261130-223019.summary`（log 與截圖含私人視窗內容，不進版控）。Wei 確認：選取後沒有警告或權限詢問，選單列紫色錄影圖示正常 |
| 斷線自動恢復（模擬器） | ✅ | Agent 重啟 ×10：10/10，中位 1.4 秒；手機斷網 10 秒 ×10：10/10，網路恢復後中位 0.4 秒；夜間時鐘下 Agent 重啟 1.9 秒恢復。`logs/T-M3/cast-fault-restart-20261130-231037.*`、`cast-fault-wifi-20261130-231254.*` |
| iPhone 實測 | — | 開發版簽章 11-16 過期（D-28），要先重裝 |
| 延遲 | — | 還沒量；M0 用條碼分析，之後接上 |

## 3. 架構

- **傳送端**：str0m 寫成 `apps/agent/core/src/cast/`，跑在 Agent 行程裡。信令走既有的 Agent WebSocket，新增 `cast_offer`、`cast_answer`、`cast_candidate`、`cast_state` 訊息；手機 hello caps 帶 `cast` 才送，舊版 App 不受影響。
- **macOS 擷取**：Rust 用 objc2 綁定 ScreenCaptureKit＋VideoToolbox，跑在 Agent（Tauri App）行程裡。
  - 為什麼不沿用 Swift 雛形另開 helper 行程：Picker 要由前景 App 叫出，helper 不是使用者剛操作的 App，會遇到 M0 記錄的「Picker 不出現」；權限也會掛在 helper 上，不是 With Mi。
  - 退路：objc2 綁定卡太久（超過 3 天）就改成 Swift helper，並把 Picker 留在 Tauri App 裡叫。
- **Windows 擷取**：windows crate 的 Windows.Graphics.Capture＋Media Foundation 硬體編碼，依序試 NVENC → AMF → QSV → MF → 軟體。
- **手機端**：網頁的 `cast` Widget 換成 `<video>`（大卡與全螢幕），RTCPeerConnection 在網頁裡；iOS／Android 原生層照 D-09 只轉送信令。

## 4. 工作順序

| 週 | 項目 | 驗證方式 |
|---|---|---|
| 1 | 3.3 傳送端＋信令（先用合成畫面）；3.4 手機視訊卡片與全螢幕 | 模擬器與 iPhone 播放合成畫面，量 fps／延遲 |
| 1–2 | 3.1 macOS 擷取（Picker、重新選取、視窗關閉／縮小／換螢幕、HiDPI）；3.5 權限引導 | 合成來源自動測；Picker 選取要 Wei |
| 2 | 定期關鍵幀＋PLI、ICE restart、斷線重連、位元率調整、機型分級 | 故障注入：斷 Wi-Fi、Agent 重啟 |
| 3 | 3.6 休眠喚醒（pmset）10 次；2 小時連續投射 | 自動腳本＋遙測 |
| 2–3 | 3.2 Windows 擷取與編碼器備援 | D-29 (a)：`cargo check` 與 CI，未實測 |

## 5. 待 Wei 決定

- ~~D-29 Windows 怎麼驗證~~：Wei 11-11 選 (a)：先寫 Windows 擷取與編碼，只做編譯與 CI 檢查，實測等有機器再補，報告標註「Windows 未實測」。

## 6. 需要 Wei 本人的項目（會列進 HUMAN_TODO）

- macOS Picker 選取視窗、多螢幕與 HiDPI 目視確認。
- iPhone 上確認投射畫面。

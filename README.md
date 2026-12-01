# With Mi（與我同在）

**把閒置的舊手機變成電腦旁邊的「桌上副儀表板」。**

手機橫放在電腦旁邊，畫面像車上的 CarPlay：一大兩小的卡片顯示時鐘、行事曆、天氣、台股、系統監控、正在播放的音樂和相簿。另外，它也能把**電腦上的某一個視窗**即時投射到手機上，例如正在跑的編譯、看盤軟體或視訊會議。

> **專案狀態：暫停開發，完成度約六成。**
> 技術驗證（M0）、配對連線（M1）、儀表板與 Widget（M2）已完成。視窗投射（M3）的 macOS 部分已經可以用，Windows 投射還沒做。
> 原作者目前沒有繼續開發的計畫。歡迎 fork 接手，下面的「[接手指南](#接手指南)」整理了從哪裡開始。

<p align="center">
  <img src="docs/screenshots/m2-emu-work.png" width="45%" alt="工作場景：大卡加兩張小卡">
  <img src="docs/screenshots/m2-emu-grid.png" width="45%" alt="格狀選單">
</p>
<p align="center">
  <img src="docs/screenshots/m2-emu-gpu.png" width="45%" alt="系統監控">
  <img src="docs/screenshots/m3-emu-synth.png" width="45%" alt="視窗投射（合成測試畫面）">
</p>

---

## 目錄

- [它能做什麼](#它能做什麼)
- [架構](#架構)
- [目前進度](#目前進度)
- [實測數據](#實測數據)
- [Repo 結構](#repo-結構)
- [建置與執行](#建置與執行)
- [接手指南](#接手指南)
- [重要技術決策與踩過的坑](#重要技術決策與踩過的坑)
- [文件索引](#文件索引)

---

## 它能做什麼

### 手機端（iOS 17+／Android 7+）

- **Dashboard**：「一大兩小」卡片，共 4 個場景（工作、會議、休閒等），左右滑動切換；另有 4×2 格狀選單和全螢幕詳情頁。
- **事件升級**：會議前 10 分鐘，行事曆卡片會自動升成大卡。
- **夜間時鐘**：22:00～06:00 自動切換成暗色大時鐘。
- **視窗投射**：電腦上選一個視窗，手機上以 720p30 即時播放（WebRTC，只走區網）。

### Widget 資料來源（電腦端 Agent 負責抓）

| Widget | 來源 | 平台 |
|---|---|---|
| 系統監控 | `sysinfo`（CPU、記憶體、網路、磁碟、溫度）＋ GPU（macOS ioreg、Windows PDH／NVML） | macOS ✅、Windows 只編譯過 |
| 媒體 | macOS `mediaremote-adapter`（所有 App，含封面），退路為 AppleScript；Windows SMTC。可在手機上播放／暫停／上一首／下一首 | macOS ✅、Windows 只編譯過 |
| 行事曆 | macOS EventKit；或任何平台用 ICS 私人網址 | ✅ |
| 天氣 | 中央氣象署開放資料（需自行申請免費 API key） | ✅ |
| 台股 | 證交所 MIS（盤中每 5 秒） | ✅ |
| 相簿 | 本機資料夾輪播 | ✅ |

### 電腦端（macOS／Windows）

- 常駐在選單列或系統匣，可開機自動啟動。
- 設定視窗：顯示配對 QR Code、選擇每個場景的 Widget、填資料來源，以及選擇要投射的視窗。

---

## 架構

```
┌──────────────── 電腦（macOS / Windows）────────────────┐
│  With Mi Agent（Tauri 2，Rust）                          │
│   ├─ withmi-agent-core                                   │
│   │   ├─ server.rs   axum：TLS WebSocket（憑證指紋釘選）  │
│   │   ├─ pairing.rs  QR 配對（一次性 128-bit 密鑰）       │
│   │   ├─ discovery.rs mDNS _withmi._tcp                  │
│   │   ├─ widgets/    各資料來源                           │
│   │   └─ cast/       視窗投射：ScreenCaptureKit →         │
│   │                  VideoToolbox H.264 → str0m WebRTC   │
│   └─ ui/             設定視窗（HTML/JS）                  │
└───────────────┬─────────────────────────────────────────┘
                │ 區網（不經雲端）
                │  ・WebSocket：配對、心跳、Widget 資料、投射信令
                │  ・WebRTC：H.264 視訊（只用 host candidates）
┌───────────────┴──────────── 手機 ───────────────────────┐
│  原生殼（iOS Swift／Android Kotlin）                      │
│   ├─ 負責 WebSocket 連線、Keychain／Keystore 存 token     │
│   └─ WebView 載入打包在 App 內的 packages/web             │
│        └─ 卡片 UI、RTCPeerConnection 播放投射            │
└─────────────────────────────────────────────────────────┘
```

- **協定**：JSON over WebSocket，詳見 [`packages/protocol/PROTOCOL.md`](packages/protocol/PROTOCOL.md)。Rust 是權威定義，Swift、Kotlin、JS 的測試都讀同一組 `fixtures/*.json`，確保跨語言一致。
- **手機 UI 共用**：iOS 與 Android 都用同一份網頁（`packages/web`），原生層只負責連線與轉送訊息（決策 D-09）。
- **不經雲端**：配對、資料與影像都只在區網內傳送，不需要帳號。

---

## 目前進度

| 里程碑 | 內容 | 狀態 |
|---|---|---|
| **M0** 技術驗證 | Mac 視窗 → iPhone 投射鏈、str0m 與 Pion 比較、2 小時記憶體測試、USB 頻寬 | ✅ Go（[`docs/m0-report.md`](docs/m0-report.md)） |
| **M1** 基礎骨架 | Agent（Tauri）、iOS／Android 配對與自動重連、CI 簽章建置 | ✅（[`docs/m1-report.md`](docs/m1-report.md)） |
| **M2** 介面＋Widget | CarPlay 風格 UI、7 種 Widget、8 小時穩定性測試 | ✅（[`docs/m2-report.md`](docs/m2-report.md)） |
| **M3** 視窗投射 | macOS 擷取＋硬體編碼＋WebRTC、斷線恢復 | 🚧 macOS 可用；Windows 未做（[`docs/m3-report.md`](docs/m3-report.md)） |
| M4～M6 | Windows 對等、上架、v1.0 | ⏸️ 未開始（[`docs/prompts/M1-M6-dispatch.md`](docs/prompts/M1-M6-dispatch.md)） |

### M3 還沒做的事

- **3.2 Windows 擷取**：Windows.Graphics.Capture＋Media Foundation 硬體編碼。目前只有規劃，沒有程式碼。
- 視窗縮小、移到其他螢幕或關閉時的處理；HiDPI 目視檢查。
- 位元率自動調整（str0m 的 BWE 還沒開）、延遲量測、release 版 CPU 量測。
- 電腦休眠喚醒後自動恢復（目標 10 秒內，跑 10 次）、連續投射 2 小時。
- 3.5 權限引導 UI。
- iPhone 實機投射測試（只在 M0 雛形與 Android 模擬器測過正式版）。

---

## 實測數據

數字出自各里程碑報告。原始測試 log（約 600 個檔案）含開發者個人環境資訊，**沒有放進公開版**，所以文件裡提到的 `logs/...` 路徑在這個 repo 中不存在。

| 項目 | 結果 |
|---|---|
| M0：Mac 視窗 → iPhone XS Max（Wi-Fi） | 畫面更新到手機顯示，延遲中位 **119 ms**、27.5 fps |
| M0：720p30 合成畫面 → iPhone XS Max | 29.7 fps，延遲 129 ms，連續 30 分鐘溫度維持 nominal |
| M2：Agent 閒置資源（release） | CPU 中位 0.8%，RSS 中位 15.8 MB |
| M2：8 小時連續運作（Android 模擬器） | 0 當機、0 斷線，記憶體 8 小時約增加 1 MB |
| M3：Mac 視窗投射 → Android 模擬器 | 1280×720，fps 中位 29，120 秒掉幀 3 |
| M3：Agent 重啟 ×10 | 10/10 自動恢復，中位 1.4 秒 |
| M3：手機斷網 10 秒 ×10 | 10/10 自動恢復，網路恢復後中位 0.4 秒 |

---

## Repo 結構

```
apps/
  agent/core/      Rust：Agent 核心（伺服器、配對、Widget、投射）＋ withmi-agentd 無頭執行檔
  agent/app/       Tauri 2 外殼（系統匣、設定視窗、開機自啟、updater）
  agent/ui/        設定視窗的網頁
  ios/App/         iOS App（Swift，xcodegen 產生專案）
  ios/WithMiKit/   iOS 連線與協定套件（Swift Package，有單元測試）
  android/         Android App（Kotlin）與 kit 模組
packages/
  protocol/        訊息協定（Rust 權威定義＋跨語言 fixtures）
  web/             手機端共用網頁 UI（卡片、投射播放）
spikes/            M0 技術驗證雛形（各自獨立建置，只當參考）
scripts/           建置、安裝、配對與各種自動化測試腳本（p1／p2／p3 對應里程碑）
ci/                簽章與公證腳本
docs/              規劃、各里程碑報告、決策紀錄、ADR
```

---

## 建置與執行

### 需要的工具

- Rust（stable）、Node 22
- macOS：Xcode、`xcodegen`（`brew install xcodegen`）
- Android：Android SDK、JDK 17

### 電腦端 Agent

```bash
# 測試
cargo test --workspace

# 只跑核心（無介面，適合開發與自動化測試）
cargo build -p withmi-agent-core --bin withmi-agentd
target/debug/withmi-agentd --pair     # 終端機顯示配對 QR
# 參數：[--data <資料夾>] [--port 47800] [--pair] [--hosts ip1,ip2] [--log <jsonl>]

# 完整 App（系統匣、設定視窗）
cargo run -p withmi-agent
```

macOS 媒體 Widget 需要先建置 `mediaremote-adapter`：

```bash
scripts/p2/build-mediaremote.sh
```

### 手機端

```bash
# Android：debug APK
cd apps/android && ./gradlew :app:assembleDebug

# iOS：產生 Xcode 專案後用 Xcode 開啟，簽章請換成你自己的 Team
cd apps/ios/App && xcodegen generate
```

iOS 簽章設定在 `apps/ios/App/project.yml`（`DEVELOPMENT_TEAM`），接手時請改成自己的 Apple Developer Team ID。

### 配對

1. 啟動 Agent，設定視窗會顯示 QR Code（或執行 `scripts/p1/pair-device.sh`，在終端機顯示）。
2. 手機 App 掃 QR 配對。之後 App 開啟時會自動連線。

> 模擬器測試：Android 模擬器看到的 Mac 位址是 `10.0.2.2`，可用 `--hosts 10.0.2.2` 讓 QR 改放這個位址。
> 測試投射時，模擬器請用 `-no-window` 啟動。有視窗時軟體繪圖會吃滿 CPU，造成掉幀。

### 投射測試入口（不需要選視窗）

```bash
WITHMI_CAST_SYNTH=1 target/release/withmi-agentd ...      # 合成動態畫面（走 VideoToolbox）
WITHMI_CAST_FILE=path/to/file.h264 target/release/withmi-agentd ...  # 播放 H.264 檔
scripts/p3/cast-emu.sh synth 90 WITHMI_CAST_SYNTH=1       # 模擬器自動測試＋遙測摘要
scripts/p3/cast-fault.sh restart 10                        # 斷線故障注入
```

### CI

`.github/workflows/ci.yml` 在 macOS 與 Windows 上跑 Rust 測試與 clippy、Swift 測試、iOS 模擬器建置、Android 測試與 APK／AAB 建置。`release.yml` 推 tag 時產出已簽章的安裝檔。簽章需要的憑證放在 GitHub Secrets，不在 repo 內。

---

## 接手指南

建議依照這個順序：

1. **先讀** [`docs/development-plan.md`](docs/development-plan.md)：整體規劃、技術選型理由和競品分析。
2. **再讀** [`docs/m3-report.md`](docs/m3-report.md)：目前做到哪裡、架構和下一步。
3. **想知道為什麼這樣做**：看 [`docs/adr/`](docs/adr/)（架構決策）和 [`docs/agent-log.md`](docs/agent-log.md)（逐日開發日誌，最新在上面；記錄了每個問題怎麼發現、怎麼修）。
4. **建議的下一步**：
   - 最有價值的是 **3.2 Windows 視窗投射**。v1.0 的差異化前提是 macOS 與 Windows 對等。
   - 或者先做 **休眠喚醒恢復** 和 **位元率調整**，把 macOS 投射做到可日常使用。

### 產品方向的老實話

原作者暫停的原因是**還沒找到殺手級使用情境**。iPhone 的「待機模式」已經涵蓋時鐘、行事曆、照片等功能，Duet Display、Spacedesk 則能把手機當副螢幕。

With Mi 比較獨特的地方是**把電腦上「某一個視窗」常駐投射到桌上的手機**，適合盯著長時間跑的工作，例如 AI 程式助理、編譯、算圖、看盤或監控畫面。如果你要接手，建議先從這個情境驗證有沒有人需要。

---

## 重要技術決策與踩過的坑

- **WebRTC 用 str0m，不用 webrtc-rs**：webrtc-rs 0.17 已凍結功能，而且有記憶體洩漏。str0m（Sans-I/O）在 2 小時測試中記憶體穩定。詳見 [`docs/adr/0001-webrtc-stack.md`](docs/adr/0001-webrtc-stack.md)。
- **macOS 一定要走 `SCContentSharingPicker`**：直接列舉視窗會觸發「繞過系統挑選器」警示，而且每月要重新確認權限。走 Picker 則不需要螢幕錄製權限。Picker 必須由使用者操作觸發，`.accessory` App 自己叫不會出現，所以放在設定視窗按鈕和選單列項目。
- **H.264 AU 切分**：IDR 前的 SPS／PPS／SEI 一定要和 IDR 放在同一個 access unit。否則 iOS 每 6 秒會卡 4 秒（M0 977420b）。
- **靜止視窗**：ScreenCaptureKit 在畫面不變時不送新幀。手機要求關鍵幀時，用最後一幀重編。
- **手機 UI 打包在 App 內**：避開 `http://192.168.x.x` 不是 secure context 的限制。原生層連 WebSocket，網頁透過橋接收發。
- **TLS 憑證指紋釘選**：Agent 用自簽憑證，QR 內含指紋，手機只信任這張憑證。
- **macOS 15.4 起 MediaRemote 不能直接載入**：改用 `mediaremote-adapter`。
- **Spotify Web API 對個人開發者幾乎封閉**：改走作業系統層的媒體控制。

---

## 文件索引

| 文件 | 內容 |
|---|---|
| [`docs/development-plan.md`](docs/development-plan.md) | 從零到 v1.0 的完整規劃、選型、時程、風險 |
| [`docs/m0-report.md`](docs/m0-report.md)～[`m3-report.md`](docs/m3-report.md) | 各里程碑驗收報告（附原始 log 路徑） |
| [`docs/adr/`](docs/adr/) | 架構決策紀錄 |
| [`docs/agent-log.md`](docs/agent-log.md) | 開發日誌（逐日、最新在上） |
| [`docs/prompts/M1-M6-dispatch.md`](docs/prompts/M1-M6-dispatch.md) | M1～M6 各里程碑的規格 |
| [`packages/protocol/PROTOCOL.md`](packages/protocol/PROTOCOL.md) | 訊息協定 |
| [`PROJECT_STATE.md`](PROJECT_STATE.md) | 專案狀態快照 |

---

## 授權

[MIT](LICENSE)。歡迎 fork、修改、商用，只要保留版權聲明。

> 這個專案大部分程式碼由 AI 程式助理（Claude Code）在作者的指導與審查下撰寫，開發過程完整記錄在 `docs/agent-log.md`。

# With Mi 代理工作日誌

> 規則見 `docs/agent-rules.md` §9（工作日誌）、§10（每日日報）。新的在上。
> 標註「〔回填〕」的條目是 2026-10-28 依 git log 與既有文件整理，不是當時寫的。

---

### 2026-12-01 09:00｜日報｜2026-11-30 工作報告

- **已執行**：
  - 11-23 日報；收尾（關模擬器、更新 PROJECT_STATE）。
  - H-27：Wei 從選單列選了一個視窗，Mac 視窗即時投射到 Android 模擬器 120 秒：fps 中位 29、掉幀 3、掉包 0；With Mi CPU 中位 7.1%（debug 版）。Wei 確認沒有警告、選單列有紫色錄影圖示（3fa19d5、f64b701）。
  - 選單列新增「選擇投射視窗…」（Wei 打不開設定視窗時也能叫出 Picker）。
  - 修正夜間時鐘蓋住投射頁造成投射停止／斷線後不恢復。
  - 斷線故障注入：Agent 重啟 10/10 自動恢復（中位 1.4 秒）、手機斷網 10 秒 10/10 自動恢復（中位 0.4 秒）（9a7ec83）。
  - 和 Wei 討論上架（App Store／TestFlight／Mac 公證都要付費帳號）與產品方向（使用情境不明確，建議先自己試用）。
- **尚未執行**：
  - 【Wei】D-28：iPhone 開發版簽章已過期。(a) 加入 Apple Developer Program（每年 US$99）；(b) 維持免費，iPhone 用線接上 Mac mini 並解鎖後，由代理執行 `scripts/p1/ios-install.sh` 重裝（7 天有效）。
  - 【代理】M3 其餘項目暫停：視窗縮小／換螢幕／關閉、release 版 CPU、延遲量測、位元率調整、休眠喚醒、2 小時連續投射、3.2 Windows、3.5 權限引導。

### 2026-11-30 23:25｜M3｜斷線故障注入：Agent 重啟、手機斷網都自動恢復；夜間時鐘擋住恢復的錯誤

- **做了什麼**：
  - `scripts/p3/cast-fault.sh`：模擬器播合成畫面，每 10 秒注入一次故障，量「恢復送畫面」的時間（Agent log「投射開始送畫面」）。
    - Agent 重啟 ×10：10 次都自動恢復，從重啟算 0.9～1.6 秒（中位 1.4）。`logs/T-M3/cast-fault-restart-20261130-231037.*`
    - 模擬器關網路 10 秒再開 ×10（`svc wifi`／`svc data`）：10 次都自動恢復，從網路恢復算 0.3～0.7 秒（中位 0.4）。`logs/T-M3/cast-fault-wifi-20261130-231254.*`
  - Agent 加 log：開始送畫面（含耗時）、ICE 狀態、手機關閉 WebRTC、手機停止投射（附原因）。網頁送 `stop` 時帶 `reason`（`hidden` 或錯誤訊息）。
  - `scripts/p3/lib/emu-daytime.sh`：測試期間把模擬器時區暫時換到白天，結束時換回（夜間時鐘會讓座標導覽點錯）。`cast-mac.sh` 也套用。
- **發現的問題**：
  - **夜間（22:00–06:00）斷線後投射不會恢復**：連線一斷 `pc` 就關掉，夜間時鐘立刻蓋回來，投射頁變成「看不到」，重連後也不會重開。改成斷線後 60 秒內不蓋夜間時鐘。23:17 實測：在投射頁等過 2 分鐘喚醒時段後重啟 Agent，1.9 秒恢復，畫面沒被蓋住。
  - 第一版腳本用「累計次數」判斷恢復，每次都算成 0.0 秒（`cast-fault-restart-20261130-230721` 作廢）；改成記下注入前的次數。
  - 手機網路斷掉時，舊的 WebSocket 半開，Agent 這端的舊投射連線約 12 秒後才以「ICE 斷線」結束；新連線不受影響。
  - 兩次看到剛開始投射約 5.5 秒就停（11-30 的 H-27 與這次故障注入的第一輪）。加了原因後確認是 `hidden`：測試腳本導覽時投射卡片被蓋住超過 5 秒，屬於測試步驟造成，不是連線問題。
- **試過但放棄**：第一次 Agent 重啟測試在夜間時鐘下 6 次都沒恢復（`cast-fault-restart-20261130-225612.log`，留本機），因而找到上面的夜間問題。
- **下一步**：視窗縮小／換螢幕／關閉（要 Wei 選視窗）、release 版 CPU、延遲量測、位元率調整、休眠喚醒、3.2 Windows。
- **相關檔案**：`packages/web/app.js`、`apps/agent/core/src/cast/{mod.rs,peer.rs}`、`scripts/p3/cast-fault.sh`、`scripts/p3/lib/emu-daytime.sh`

### 2026-11-30 22:35｜M3｜H-27 第一次 Mac 視窗即時投射到模擬器

- **做了什麼**：
  - Wei 從選單列叫出系統的視窗選取畫面，選了一個播放影片的瀏覽器視窗。Android 16 模擬器（無視窗模式）收 120 秒：1280×720、fps 25～31（中位 29）、解碼 3155 幀、掉幀 3、掉包 0、jitter 1 ms。With Mi CPU 中位 7.1%（每 10 秒取樣 12 次，2.8～15.5%）。注意：這是 debug 版 App，含擷取、編碼與 str0m，release 版要再量。
  - 前一輪也確認「重新選取」可用：同一條串流換了 5 次視窗。
  - 選單列 With Mi 圖示新增「選擇投射視窗…」（Wei 回報打不開設定視窗；點選單同樣算使用者操作，Picker 會出現）。
  - `scripts/p3/cast-mac.sh`：確認手機已送出 `start` 才往下走，失敗就先點一下（喚醒夜間時鐘或離開詳情頁）再試。
- **發現的問題**：
  - 晚上 22 點後手機進夜間時鐘，喚醒 2 分鐘後會蓋回投射頁；網頁判定看不到畫面，5 秒後自動停止投射。改成投射連線中不進夜間時鐘（`packages/web/app.js`），重裝 APK 後確認播放 2 分鐘沒被蓋掉。
  - 腳本比對 log 字串時沒考慮顏色控制碼，誤判手機沒送出 `start`；改成只比對 `String("start")`。
- **試過但放棄**：前兩輪沒有結果（第一輪 5 分鐘內沒選到；第二輪手機停在夜間時鐘）。log 留本機。
- **不進版控**：這次的 `.log`、`.jsonl`、`.png` 含 Wei 選的視窗標題與畫面（私人內容），只 commit `.summary`。
- **Wei 目視（11-30 回覆）**：選取後沒有警告或權限詢問，選單列有紫色錄影圖示。H-27 完成。
- **下一步**：視窗縮小／換螢幕／關閉、release 版 CPU、延遲量測。
- **相關檔案**：`apps/agent/app/src/main.rs`、`packages/web/app.js`、`scripts/p3/cast-mac.sh`、`logs/T-M3/cast-mac-20261130-223019.summary`

### 2026-11-30 09:00｜日報｜2026-11-23 工作報告

> 11-24～11-29 沒有工作，這份報告寫的是最近一個工作日 11-23。

- **已執行**：
  - 11-11 日報；Wei 要求補記憶（狀態回顧）；記憶新增「遠端開發環境」（MacBook Pro 經 SSH 連 Mac mini，Tailscale 尚未裝）。
  - 3.4：iOS／Android 原生層轉送 `cast` 信令；Android 16 模擬器第一次播出投射畫面：720p、fps 30～31、掉幀 0（ef67ef3）。
  - 3.1：VideoToolbox 硬體編碼（Rust objc2）＋合成畫面來源；模擬器（無視窗模式）fps 29～30、掉幀 0、Agent CPU 中位 2.0%（f1a631f）。查出有視窗的模擬器會吃滿 CPU 造成掉幀，不是編碼器問題。
  - 3.1：ScreenCaptureKit 視窗擷取（Picker、重新選取、靜止視窗補關鍵幀）、設定視窗「視窗投射」按鈕、`scripts/p3/cast-mac.sh`；修正 Android 沒畫面時灰色播放鍵蓋住提示（d5b69c6）。
  - 兩次推送的 CI（Windows 編譯）都通過。
  - 收尾：關掉模擬器，更新 PROJECT_STATE。
  - 更正：11-23 收尾訊息誤用英文，Wei 指正；已寫進記憶，之後給 Wei 的文字一律繁體中文。
- **尚未執行**：
  - 【Wei】H-27：選一個視窗投射到模擬器，約 5 分鐘。要坐在 Mac mini 前面或用遠端桌面（DeskIn）。步驟：跟代理說「可以開始」→ 代理執行 `scripts/p3/cast-mac.sh`，With Mi 設定視窗跳出 → 捲到「視窗投射」按「選擇視窗…」→ 在系統選取畫面點一個沒有私人內容的視窗（例如空白文字編輯）→ 2 分鐘內在該視窗打字或拖動 → 回報有沒有警告或權限詢問、選單列有沒有紫色錄影圖示。
  - 【Wei】D-28：iPhone 上 With Mi 的開發版簽章 11-16 已過期。(a) 加入 Apple Developer Program（每年 US$99）；(b) 維持免費，接上 iPhone 解鎖後由代理執行 `scripts/p1/ios-install.sh` 重裝。iPhone 投射實測前要先處理。
  - 【代理】視窗縮小／換螢幕／關閉的處理與測試、HiDPI 目視（要 Wei）、3.5 權限引導、延遲量測、斷線重連、位元率調整、休眠喚醒 10 次、2 小時連續投射、3.2 Windows 擷取（只編譯）。

### 2026-11-23 19:50｜M3｜3.1 ScreenCaptureKit 擷取與設定視窗按鈕（等 Wei 選視窗實測）

- **做了什麼**：
  - `cast/mac/capture.rs`：照 M0 Swift 雛形改寫成 Rust（objc2 `define_class!`）。SCContentSharingPicker 只允許選單一視窗；選好後開 SCStream（1280×720、30 fps、420v、`scalesToFit`、不含游標），只編 `complete` 幀，交給 VideoToolbox 編碼器。再按一次是重新選取，同一條串流換視窗（`updateContentFilter`），並強制出關鍵幀。擷取中止（例如視窗關掉）就清掉來源，手機顯示「電腦端還沒選擇」。
  - 靜止視窗（M0 T-18）：ScreenCaptureKit 畫面不變就不送幀；手機要關鍵幀、但 150 ms 內沒有新幀時，用最後一幀重編成關鍵幀。
  - 編碼器時間戳改用實際經過時間（擷取幀間隔不固定）；合成畫面單元測試仍通過。
  - 設定視窗新增「視窗投射」：目前來源、「選擇視窗…／換一個視窗…」、「停止投射」。Tauri 指令 `cast_pick` 在主執行緒叫 Picker（使用者按按鈕觸發，避開 `.accessory` App 叫不出 Picker 的問題）。Windows 回「還沒完成」。
  - App 加測試用環境變數 `WITHMI_DATA_DIR`、`WITHMI_HOSTS`、`WITHMI_EVENT_LOG`，讓模擬器沿用 `build/p2-agent-data` 的配對連到 App。
  - `scripts/p3/cast-mac.sh`：啟動 App → 模擬器進投射頁 → 等人選視窗 → 錄遙測與 CPU。
  - 自己驗證到的部分：App 用測試資料夾啟動，模擬器連上，投射頁顯示「電腦端還沒選擇要投射的視窗」。Picker 與實際擷取還沒跑過（要有人點選）。
- **發現的問題**：沒有畫面時，Android WebView 在 `<video>` 上畫預設的灰色播放鍵，蓋住提示文字。改成沒有畫面時隱藏 `<video>`，重裝 APK 後確認正常。
- **下一步**：Wei 做 H-27（選視窗實測）；之後處理視窗縮小／換螢幕、HiDPI 目視、3.5 權限引導；Windows CI 看這次 push 的結果。
- **相關檔案**：`apps/agent/core/src/cast/mac/capture.rs`、`cast/mod.rs`、`apps/agent/app/src/main.rs`、`apps/agent/ui/`、`packages/web/style.css`、`scripts/p3/cast-mac.sh`、`docs/HUMAN_TODO.md`（H-27）

### 2026-11-23 19:30｜M3｜3.1 VideoToolbox 硬體編碼接上投射（合成畫面）

- **做了什麼**：
  - `cast/mac/encoder.rs`：Rust（objc2-video-toolbox 0.3）建 VTCompressionSession，設定照 M0 0.1：real-time、不重排幀、H.264 baseline、2 秒一個關鍵幀、不延遲出幀，預設 2.5 Mbps。輸出由 AVCC 轉成 Annex-B，關鍵幀前補 SPS／PPS；手機要關鍵幀（加入、PLI）時強制出關鍵幀。實測有用到硬體編碼器（`hardware=true`）。
  - `cast/mac/synth.rs`：`WITHMI_CAST_SYNTH=1` 時，Agent 自己畫 1280×720 移動斜紋＋方塊，交給編碼器。這樣不用 Picker 選取（要 Wei 本人）也能自動測整條路。沒有手機在看就不畫不編。
  - 單元測試：真的編 30 幀，檢查第一幀是 SPS、PPS、IDR，強制關鍵幀有生效。
  - `scripts/p3/cast-emu.sh`：開 Agent → 模擬器開 App 進投射頁 → 等 N 秒 → 整理遙測與 CPU。
  - Android 16 模擬器（無視窗）各跑 90 秒：
    - 合成畫面＋VideoToolbox：fps 29～30、掉幀 0、掉包 0、jitter 0 ms；Agent CPU 中位 2.0%（含畫圖；每 10 秒取樣 9 次）。
    - 對照組 M0 測試檔：fps 30～32、掉幀 4、掉包 0；Agent CPU 中位 0.4%。
- **為什麼這樣做**：先用合成畫面確認「編碼 → str0m → 手機」沒問題，接 ScreenCaptureKit 時出問題就只要查擷取那一段。
- **試過但放棄**：
  - 第一次用「有視窗」的模擬器測，fps 只有 2～22、掉幀比解出來的還多，Agent CPU 約 11%。改成 500 kbps、改成幾乎不動的畫面都一樣；用 M0 測試檔當對照組也一樣掉幀。模擬器的 qemu 吃滿約 4.1～4.9 核，且 API 36 強制軟體繪圖（SwiftShader），所以判定是模擬器畫面輸出吃掉 CPU，不是編碼器。改用 `-no-window` 後兩組都正常。這幾輪的 log 留在本機，不列為結果。
  - 11% 那次另外量了畫圖成本：每幀約 1.0 ms（`cargo test --release -- --ignored synth_cost`），不是主因。
- **發現的問題**：
  - 模擬器測投射要用 `-no-window`，已寫進腳本註解。
  - 合成畫面一開始重複用同一塊 pixel buffer，編碼器非同步讀，可能被下一幀蓋掉；改成輪流用 3 塊。
- **下一步**：ScreenCaptureKit 擷取視窗＋設定視窗按鈕叫出 SCContentSharingPicker（選視窗要 Wei 本人）；HiDPI／視窗關閉／縮小處理；3.5 權限引導。
- **相關檔案**：`apps/agent/core/src/cast/mac/`、`cast/source.rs`、`scripts/p3/cast-emu.sh`、`logs/T-M3/cast-synth-20261123-192511.*`、`logs/T-M3/cast-file-20261123-192326.*`、`docs/screenshots/m3-emu-synth.png`

### 2026-11-23 19:05｜M3｜投射第一次播出來（Android 模擬器）

- **做了什麼**：
  - iOS／Android 原生層轉送 `cast`（兩個方向），hello caps 加 `cast`；投射信令不快取。Android APK 與 iOS 模擬器版建置成功。
  - Android 16 模擬器實測：Agent 用 `WITHMI_CAST_FILE=artifacts/pattern-720p30.h264`、`--hosts 10.0.2.2`，手機開「視窗投射」詳情頁，畫面播出。遙測 15 筆：1280×720、fps 30～31、掉幀 0、掉包 0、jitter 1 ms。Agent 播放中 CPU 約 0.5%（top 單次取樣）。
  - 離開投射頁 5 秒後網頁送 `stop`，Agent 記「投射連線結束」，再進來會重新連上。
  - Agent 加投射 log（開始、結束、中斷；信令為 debug）。
- **試過但放棄**：第一次檢查「停止」時用 Agent 的 UDP socket 數量判斷，但 mDNS 本身就佔 UDP，數量不會歸零，誤以為沒停。改看 log 才確認有停。127.0.0.1 上一直存在的那個 UDP socket 在投射開始前就有，推測是 mdns-sd 的內部通道，沒有再查。
- **發現的問題**：離開投射頁後，手機還會送幾筆 ICE `candidate`，Agent 找不到連線就忽略，沒有影響。
- **下一步**：iPhone 實測（先處理 D-28 重裝）；延遲量測；3.1 macOS 擷取。
- **相關檔案**：`apps/ios/App/Sources/ConnectionController.swift`、`MainViewController.swift`、`apps/android/app/src/main/java/tw/withmi/app/ConnectionController.kt`、`MainActivity.kt`、`logs/T-M3/`

### 2026-11-23 18:50｜日報｜2026-11-11 工作報告

> 11-12～11-22 沒有工作，這份報告寫的是最近一個工作日 11-11。

- **已執行**：
  - 11-09 日報；H-24 完成、H-25 Wei 決定先跳過。
  - Wei 指示合併 PR #5（cde58e0），M2 全部進 main。
  - M3 開工：分支 `feature/p3-projection`、`docs/m3-report.md` 計畫；D-29 Wei 選 (a)（Windows 只做編譯檢查）。
  - 3.3：協定新增 `cast` 信令訊息，三邊 fixtures 通過；Agent `cast/` 模組（str0m 0.24.1 rust-crypto、ice-lite、測試檔來源），測試與 clippy 通過（d4187d4）。
  - 3.4：網頁投射播放（共用 `<video>`、自動 start／stop、遙測），只檢查過語法（18c3b41）。
- **尚未執行**：
  - 【代理】iOS／Android 原生層轉送 `cast`、hello caps 加 `cast`；模擬器與 iPhone 實際播放，量 fps／延遲。投射還沒真的播過。
  - 【代理】3.1 macOS 擷取、3.5 權限引導、斷線重連、休眠喚醒、2 小時連續投射、3.2 Windows（只編譯）。
  - 【Wei】D-28：iPhone 上 With Mi 的開發版簽章 **11-16 22:31 已過期**。(a) 付費開發者帳號 US$99／年；(b) 維持免費，接上 iPhone 解鎖後由代理重裝。iPhone 實測前要先處理。
  - 【Wei，要上架 Play 時】H-25 上傳金鑰。
  - 【缺設備】Android 7 實機 fps、3 台測試機、Windows 實測。

### 2026-11-11 22:30｜M3｜3.3 傳送端與 3.4 網頁播放（進行中）

- **做了什麼**：
  - D-29：Wei 選 (a)，Windows 只做編譯檢查。
  - 協定新增雙向 `cast` 訊息（PROTOCOL.md「視窗投射」），Rust／Swift／Kotlin fixtures 測試通過。
  - Agent `cast/` 模組：str0m 0.24.1（rust-crypto）、ice-lite、每支手機一條連線、測試檔畫面來源（`WITHMI_CAST_FILE`），27 個單元測試與 clippy 通過。
  - 網頁：投射卡片與詳情頁共用一個 `<video>`，看不到超過 5 秒送 `stop`，遙測帶 `cast` 統計。只檢查過語法。
- **為什麼這樣做**：str0m 0.6.3 預設要編 OpenSSL，Windows CI 容易出問題；0.24 可用純 Rust 加密。M0 的量測是 0.6.3，M3 要重測。
- **尚未做**：iOS／Android 原生層轉送 `cast`（hello caps 加 `cast`）；模擬器與 iPhone 實測；投射還沒真的播過。
- **相關檔案**：`apps/agent/core/src/cast/`、`packages/web/app.js`、`packages/protocol/PROTOCOL.md`

### 2026-11-11 20:45｜M3｜合併 PR #5，開始 M3 視窗投射

- **做了什麼**：
  - Wei 指示「合併並開始 M3」。PR #5 CI 全過，代理合併（cde58e0），從 main 開 `feature/p3-projection`。
  - 盤點：產品程式還沒有 WebRTC；`spikes/webrtc-str0m`、`spikes/mac-capture`、`spikes/shared-web` 可參考；`spikes/win-capture` 是空的。
  - 寫 `docs/m3-report.md`（計畫版）：架構、工作順序、待決事項；HUMAN_TODO 加 D-29。
- **為什麼這樣做**：
  - macOS 擷取放進 Agent 行程（objc2），不另開 Swift helper：Picker 要由使用者剛操作的前景 App 叫出，權限也要掛在 With Mi 上。綁定卡超過 3 天就退回 Swift helper。
  - 先做傳送端與手機播放（合成畫面），沒有 Wei 在場也能測完；擷取接上後再做 Picker。
- **下一步**：3.3 傳送端＋信令、3.4 手機視訊卡片；等 Wei 回覆 D-29。
- **相關檔案**：`docs/m3-report.md`、`docs/HUMAN_TODO.md`

### 2026-11-11 20:22｜日報｜2026-11-09 工作報告

> 11-10 沒有工作，這份報告寫的是最近一個工作日 11-09。

- **已執行**：
  - D-27：Wei 同意下載 mediaremote-adapter v0.7.7，macOS 媒體改用 adapter、不能用時退回 AppleScript；CI 補建置步驟。開 PR #5（帶上 PR #4 合併後才推的 soak 文件）。
  - 媒體控制實測：播放／暫停／上一首／下一首都送到播放器。
  - Wei 選「保留 10 分鐘」：停止播放後「休閒」場景保留 10 分鐘，模擬器確認暫停後仍可在 Dashboard 按播放。
  - H-26：Wei 在 App 設定視窗存檔成功、允許行事曆權限。
  - iPhone 的 With Mi 開發版簽章 11-04 過期；Wei 重新登入 Xcode、信任憑證後重裝，新簽章到 11-16 22:31。`ios-install.sh` 改成建置失敗就停止。
  - H-21：Wei 填入中央氣象署 key，iPhone 配對後天氣卡、行事曆卡正常（Wei 目視）。
  - H-24：Wei 看過 GitHub 帳單，沒有問題。H-25 Wei 決定先跳過。
- **尚未執行**：
  - 【Wei】審查並合併 PR #5（CI 全過，可合併）。
  - 【Wei】D-28：iOS 開發版每 7 天過期，(a) 付費開發者帳號 US$99／年，(b) 維持免費、過期時接上 iPhone 解鎖由代理重裝。下次過期 11-16 22:31。
  - 【Wei，要上架 Play 時】H-25 上傳金鑰。
  - 【代理】PR #5 合併後開始 M3 視窗投射（`feature/p3-projection`）。
  - 【代理】平日 08:30–09:00 看一次台股 `session`；App 名稱對照表外的 App 顯示 bundle id 最後一段（例如 claudefordesktop）。
  - 【缺設備】Android 7 實機 fps、3 台測試機、Windows 實測。

### 2026-11-09 22:45｜M2｜iPhone 重裝；H-21 天氣與 EventKit 實機確認

- **做了什麼**：
  - Wei 回報「手機上的 withmi 無法使用」。查到 `tw.withmi.app` 的開發版 profile 在 11-04 20:46 過期（免費 Personal Team 只有 7 天）。
  - 第一次重跑 `scripts/p1/ios-install.sh`：Xcode 又出現「No Accounts」（10-28 也發生過，原因未明）。Wei 在 Xcode 重新登入 Apple ID 後建置成功，新 profile 到 11-16 22:31；Wei 在 iPhone 信任開發者憑證後啟動成功。
  - Wei 用 iPhone XS Max 配對電腦端 App，回報天氣卡、行事曆卡「都正常」。M2-06 改 ✅，EventKit 真實行程確認。
  - `ios-install.sh` 修正：建置失敗時直接停止。
- **為什麼這樣做**：天氣 key 只存在 App 設定裡，代理不讀、不複製，所以用 Wei 的手機配對 App 來看。
- **發現的問題**：
  - `ios-install.sh` 原本只用 grep 過濾 xcodebuild 輸出、沒檢查結果，建置失敗後拿上次的舊 .app 去裝，報出「profile 已過期」，容易誤判原因。
  - 天氣與行事曆是 Wei 目視回報，代理沒看到畫面；天氣回應格式沒有另外檢查。
  - iOS 開發版每 7 天過期，列為 D-28 待 Wei 決定。
- **下一步**：H-25、H-24、D-28。
- **相關檔案**：`scripts/p1/ios-install.sh`、`docs/HUMAN_TODO.md`

### 2026-11-09 21:40｜M2｜H-26 設定視窗與行事曆權限

- **做了什麼**：Wei 打開重建後的 `With Mi.app` 操作設定視窗。`~/Library/Application Support/tw.withmi.agent/settings.json` 在 21:36 更新：「休閒」大卡由媒體改為系統監控，`eventkit` 為 true。App 執行中，mediaremote-adapter 的 stream 也有啟動。
- **為什麼這樣做**：真實視窗的存檔與行事曆權限只能由 Wei 本人操作。
- **發現的問題**：
  - macOS 的權限資料庫讀不到，權限是否允許只能以 Wei 的回覆為準（「有，按了好」）。
  - 這個 App 的 Agent 沒有配對任何手機，手機上的真實行程還沒看到。
- **下一步**：H-21 天氣 API key；之後用手機配對 App 確認行事曆。
- **相關檔案**：`docs/m2-results.md`（M2-11、M2-12）

### 2026-11-09 19:50｜M2｜停止播放後「休閒」保留 10 分鐘

- **做了什麼**：Wei 選「保留 10 分鐘」。`scenes.rs` 記最後一次播放的時間，停止後 10 分鐘內仍判定「休閒」，標題改顯示「停止播放後保留 10 分鐘」。
- **為什麼這樣做**：和手動滑動覆寫的 10 分鐘一致；只改判斷條件，不動手機端。
- **驗證**：模擬器＋自製測試音：在 Dashboard 按暫停，20 秒後畫面仍是「休閒」、播放鍵還在，再按一次測試音恢復播放（網頁收到 pause、play）。cargo test、clippy 通過。
- **相關檔案**：`apps/agent/core/src/widgets/scenes.rs`

### 2026-11-09 19:15｜M2｜媒體控制實測；CI 補建置 adapter

- **做了什麼**：
  - PR #5 的 Rust（macos-15）失敗：tauri-build 在 `cargo build` 就檢查 `tauri.macos.conf.json` 的 framework 存在。CI 的 macOS Rust job 先跑 `scripts/p2/build-mediaremote.sh`（6770d99），之後 CI 全綠。
  - 媒體控制實測：在內建瀏覽器播自製測試音（ffmpeg 產生的 330 Hz 音檔），Agent 用 adapter，從模擬器按 播放／下一首／上一首／暫停，網頁依序收到 play、nexttrack、previoustrack、pause。
- **為什麼這樣做**：Wei 的 Safari 影片是暫停狀態，直接送「播放／暫停」會讓它開始播，所以自己開一個播放來源。
- **發現的問題**：
  - Dashboard 上按暫停後，5 秒內場景規則（`scenes.rs`：有播放才是「休閒」）就把畫面切到「相簿」，媒體大卡跟著消失，第二下點到相簿。格狀頁 → 媒體控制的詳情頁不受影響。
  - 不在對照表裡的 App 會顯示 bundle id 最後一段，例如 Claude 顯示成「claudefordesktop」。
- **下一步**：Wei 決定「休閒」在停止播放後要不要保留一段時間；接著做 H-26。
- **相關檔案**：`.github/workflows/ci.yml`、`apps/agent/core/src/widgets/scenes.rs`

### 2026-11-09 19:05｜M2｜D-27 mediaremote-adapter

- **做了什麼**：
  - Wei 11-09 選 (a) 並同意下載 `ungive/mediaremote-adapter` v0.7.7 原始碼（40 個檔案、約 138 KB，BSD-3）。
  - 新增 `scripts/p2/build-mediaremote.sh`：固定 commit e3ff502，用 clang 照它的 CMakeLists 編 framework（arm64＋x86_64）與測試程式，ad-hoc 簽章。
  - 新增 `widgets/mediaremote.rs`：啟動時跑 `test`，通過才常駐 `stream --no-diff --micros`，轉成手機媒體卡格式（app 名稱、播放中位置推算、封面 data URI）；`media.rs` 改成先用 adapter，不能用才用 AppleScript。
  - 打包：`tauri.macos.conf.json` 加 framework；release workflow 的 macOS job 先建置。
- **為什麼這樣做**：
  - 不用 cmake：這台 Mac 沒裝，CMakeLists 很短，直接用 clang 編，少一個要下載的工具。
  - 用 `stream` 不用每 2 秒 `get`：`get` 每次要起 perl 並帶上整張封面。
  - Perl 腳本與測試程式放進 framework 的 Resources：App 只要打包一個 framework。tauri 的 `resources` 在 `cargo build` 時就會檢查檔案存在，會讓 Windows CI 失敗。
- **試過但放棄**：只靠 `kill_on_drop` 收 adapter：實測 Agent 被 kill -9 後 perl 一直留著（暫停中沒有輸出，不會因 SIGPIPE 結束）。改成外面包一層 sh，每 5 秒確認 Agent 還在。
- **發現的問題／更正**：
  - debug 版 App 沒有簽章（只有 linker 簽章），`codesign --verify --deep --strict` 本來就不過；ad-hoc 簽一份副本後 strict 驗證通過，framework 本身簽章正常。
  - 模擬器截圖出現 Wei 正在看的 Safari 影片，屬於私人內容，沒有存進 repo；控制按鈕沒有按。
  - PR #4 在 96b7c17、3a4f3db 推上去之前就合併了，這兩個 commit 改由這次的 PR 帶進 main。
- **下一步**：開 PR；沒有人播放時實測控制按鈕。
- **相關檔案**：`scripts/p2/build-mediaremote.sh`、`apps/agent/core/src/widgets/mediaremote.rs`、`apps/agent/core/src/widgets/media.rs`、`apps/agent/app/tauri.macos.conf.json`、`.github/workflows/release.yml`

### 2026-11-09 18:45｜日報｜2026-11-06 工作報告

> 11-07、11-08 沒有工作，這份報告寫的是最近一個工作日 11-06。

- **已執行**：
  - 11-05 日報。
  - 發現 11-05 那次 soak 的相簿、行事曆測試檔已被清空，判定不算數（96b7c17）。
  - 測試檔改放 `build/p2-fixtures/` 後重跑 M2-04：7.98 小時，Agent CPU 中位數 0.80%、最大 2.00%；RSS 最大 51.3 MB，斜率 +0.15 MB/小時；斷線 0 次；log 沒有警告（3a4f3db）。
- **尚未執行**：
  - PR #4 已在 11-05 23:02 合併（2018f4e），96b7c17、3a4f3db 是之後才推的，**還沒進 main**；這次改開 `feature/p2-mediaremote`，兩個 commit 一起帶進新 PR。
  - 【代理】D-27 mediaremote-adapter：Wei 11-09 回覆「加」；下載前先列出檔案請 Wei 確認。
  - 【代理】手機 fps 有 3 筆低於 50（07:06–07:13），原因未查。
  - 【Wei】H-26 打開 `target/debug/bundle/macos/With Mi.app`，在設定視窗改一項設定並存檔，勾選行事曆並同意權限，再回報結果。
  - 【Wei】H-25 上傳金鑰；H-21 中央氣象署 API key；H-22 macOS「自動化」權限；H-23（可選）ICS；H-24 GitHub 帳單。
  - 【代理】平日 08:30–09:00 實際看一次台股 `session`。
  - 【缺設備】Android 7 實機 fps、3 台測試機、Windows 實測。

### 2026-11-06 14:41｜M2｜M2-04 最終版 soak 完成

- **做了什麼**：補回測試檔後用 2e944fb 重跑（06:39–14:39）：7.98 小時、438 筆；Agent CPU 中位數 0.80%、p95 1.40%、最大 2.00%；RSS 中位數 15.8 MB、最大 51.3 MB，斜率 +0.15 MB/小時；斷線 0 次；fps 中位數 60、最低 38.2。寫入 `docs/m2-results.md`、`docs/m2-report.md`，10-30 的數據移到歷史紀錄。
- **為什麼這樣做**：這次先查 log 再判定：WARN／ERROR 都是 0 筆，相簿、行事曆、台股沒有報錯。
- **發現的問題／更正**：
  - 手機 fps 有 3 筆低於 50（07:06 兩筆 38.2、48；07:12 一筆 38.4），RSS 最高點 51 MB 在 07:14，時間接近，但沒有查出原因，也不確定有關。Agent CPU 沒有超標。
  - RSS 最大值回到 51.3 MB，符合上一筆「相簿沒跑才掉到 20.4 MB」的推測，但沒有單獨驗證。
  - 天氣沒有 key、媒體沒有播放，這兩個來源 soak 沒有實際資料。
  - 磁碟可用空間 3.5 GB（早上 06:38 是 5.6 GB），接近 3 GB 門檻。
- **下一步**：等 Wei 審查 PR #4 與決定 D-27。
- **相關檔案**：`logs/T-M2/soak-20261106-063931.{summary,samples.csv}`、`docs/m2-results.md`、`docs/m2-report.md`

### 2026-11-06 06:42｜M2｜M2-04 第三次 soak 無效，補回測試檔重跑

- **做了什麼**：
  - 第三次 soak（11-05 22:37–11-06 06:37，2e944fb）跑完：7.98 小時、438 筆；Agent CPU 中位數 0.70%、p95 0.90%、最大 1.10%；RSS 中位數 16.0 MB、最大 20.4 MB，斜率 −0.22 MB/小時；斷線 0 次；fps 中位數 60、最低 57.4。
  - 檢查 log 時發現相簿與行事曆全程失敗，這次不判定 M2-04，結果放進歷史紀錄。
  - 測試照片與 ICS 改放 `build/p2-fixtures/`，用最終版重跑 8 小時。
- **為什麼這樣做**：摘要只看 CPU、RSS、fps，看不出資料來源是否正常。相簿沒有解碼與縮圖，RSS 最大值從 58.1 MB 掉到 20.4 MB 很可能與此有關（尚未驗證），這份數字不能代表最終版的資源用量。
- **發現的問題／更正**：
  - log 有相簿「資料夾裡沒有 JPEG／PNG 照片」960 筆、行事曆 404 共 100 筆、台股連線失敗 3 筆。10-30 那次這些警告都是 0 筆。
  - 原因：測試檔放在 scratchpad，`photos`、`ics` 資料夾在 11-04 00:00 被清空（誰清的沒有查到）。開跑前我沒有確認。
  - 11-05 的 PR #4 與文件寫「重跑中」，這次重跑結果不算數。
- **下一步**：重跑結束後先檢查 log 警告，再寫入 `docs/m2-results.md`、`docs/m2-report.md`、PR #4 說明。
- **相關檔案**：`logs/T-M2/soak-20261105-223754.{summary,samples.csv,jsonl,log}`、`docs/m2-results.md`

### 2026-11-06 06:40｜日報｜2026-11-05 工作報告

- **已執行**：
  - 依 Wei 指示合併 PR #3（cb86d0b）；開 `feature/p2-finish` 與 PR #4。
  - GPU（macOS ioreg、Windows PDH＋NVML）、Windows SMTC、EventKit、App 權限設定、AAB 建置與 CI 產物（2e944fb）。PR #4 的 CI 全過（Windows、macOS、Android、Swift、iOS）。
  - 啟動最終版 8 小時 soak。
- **尚未執行**：
  - 【Wei】D-27 mediaremote-adapter 要不要加：(a) 下載第三方 `ungive/mediaremote-adapter` 建置打包，保留 AppleScript 備援；(b) 先不加，瀏覽器播放讀不到。
  - 【Wei】審查並合併 PR #4（代理不合併）。
  - 【Wei】H-26 打開 With Mi App 操作設定視窗、勾選行事曆並同意權限（`target/debug/bundle/macos/With Mi.app`）。
  - 【Wei】H-25 自己產生 Android 上傳金鑰，設成 CI secrets。
  - 【Wei】H-21 到 opendata.cwa.gov.tw 取得授權碼，自己填進設定視窗；H-22 macOS「自動化」權限；H-23（可選）ICS 私人網址；H-24 確認 GitHub 付款方式與 Actions 花費上限。
  - 【代理】平日 08:30–09:00 實際看一次台股 `session`。
  - 【缺設備】M2-05 Android 7 實機 fps；3 台測試機；Windows 實測。

### 2026-11-05 22:36｜M2｜PR #3 合併；GPU、Windows SMTC、EventKit、AAB

- **做了什麼**：
  - Wei 指示合併 PR #3（cb86d0b），從 main 開 `feature/p2-finish` 做 M2 剩餘項目。
  - GPU：macOS `ioreg`、Windows PDH＋NVML，模擬器顯示 GPU 1%。
  - Windows SMTC 媒體控制（含封面）。
  - EventKit（設定開啟才用）；App 加 `Info.plist`、`Entitlements.plist`。
  - AAB 建置與 CI 產物，簽章走環境變數（H-25）。
- **為什麼這樣做**：
  - GPU 不用 macmon：IOReport 是私有 API，IORegistry 是公開的，一次約 10 ms。代價是沒有 GPU 功耗。
  - EventKit 預設關：沒有用途說明就要權限，行程會被系統終止；開啟前先檢查 Info.plist。
- **試過但放棄**：想用控制權限操作真實設定視窗，11-05 請求沒有通過，沒有重複要求，改用瀏覽器＋模擬後端測畫面邏輯。
- **發現的問題／更正**：
  - 打包版之前缺用途說明與 entitlements，H-22 的自動化權限很可能會被擋。
  - 磁碟可用空間建置後掉到 3.8 GB；清掉 Windows 檢查用的暫存，目前還高於 3 GB 門檻。
  - 啟動 App 時在 `~/Library/Application Support/tw.withmi.agent` 建了設定資料（H-26 備註）。
- **下一步**：等 D-27、H-25、H-26；用最終版重跑 8 小時 soak（M2-04）。
- **相關檔案**：`apps/agent/core/src/widgets/gpu.rs`、`smtc.rs`、`eventkit.rs`、`docs/screenshots/m2-emu-gpu.png`

### 2026-11-05 22:10｜日報｜2026-11-04 工作報告

- **已執行**：
  - PR #3 說明改寫成繁體中文、更正 Dock 項目、補上未完成項目（Wei 回覆「1」）；標題依 Wei 指示改成中文。
  - 11-03 日報（7d9f183）；這個 commit 的 CI 全過（7 成功、2 略過）。
- **尚未執行**：
  - 【Wei】審查並合併 PR #3（代理不合併）。目前可合併、沒有審查意見。
  - 【Wei】H-24 GitHub 帳單：到 GitHub → Settings → Billing and plans 確認付款方式與 Actions 花費上限，CI 恢復可能只是額度重置。
  - 【Wei】H-21 中央氣象署 API key：到 opendata.cwa.gov.tw 註冊、取得授權碼，自己填進電腦端設定視窗的「天氣」欄位。
  - 【Wei，回家做】H-22 macOS「自動化」權限：Agent 第一次控制「音樂」時按「好」，或到 系統設定 → 隱私權與安全性 → 自動化 打開。
  - 【Wei，可選】H-23 ICS 行事曆私人網址，自己填進設定視窗。
  - 【代理】平日 08:30–09:00 實際看一次台股 `session`；設定視窗實際操作一遍；GPU（macmon）、EventKit、mediaremote-adapter、Windows SMTC、AAB。
  - 【缺設備】M2-05 Android 7 實機 fps；3 台測試機。

### 2026-11-04 14:08｜日報｜2026-11-03 工作報告

- **已執行**：
  - 補寫 10-30 日報，並把 10-30 16:20 那條 soak 條目移到正確位置（4818bb0）。
  - M2 2.8：台股開盤前改顯示「尚未開盤」；開盤前輪詢最晚在 09:00 醒來，不會晚 9 分鐘才開始盤中更新（4818bb0）。
  - CI：GitHub 額度恢復，PR #3 上 Rust（macOS／Windows）、Android、Swift、iOS 五項全過（run 41645953813）。
  - Wei 從 Claude Code 介面開了 PR #3（`feature/p2-ui-widgets` → `main`），目前可合併，沒有審查意見。
- **尚未執行**：
  - 【代理，今天】PR #3 說明改寫成繁體中文、更正 Dock 項目、補上未完成項目（Wei 11-04 回覆「1」）。
  - 【Wei】審查並合併 PR #3（代理不合併）。
  - 【Wei，優先 1】H-24 GitHub 帳單：CI 已恢復，但要確認是額度重置還是付款問題已處理，否則下個月可能再停。到 GitHub → Settings → Billing and plans 查看付款方式與 Actions 花費上限。
  - 【Wei，優先 2】H-21 中央氣象署 API key：到 opendata.cwa.gov.tw 註冊、取得授權碼，自己填進電腦端設定視窗的「天氣」欄位。之後代理實測 M2-06。
  - 【Wei，回家做】H-22 macOS「自動化」權限：Agent 第一次控制「音樂」時按「好」，或到 系統設定 → 隱私權與安全性 → 自動化 打開。之後代理實測 M2-07。
  - 【Wei，可選】H-23 ICS 行事曆私人網址，自己填進設定視窗。
  - 【代理】平日 08:30–09:00 實際看一次台股 `session`；設定視窗實際操作一遍；GPU（macmon）、EventKit、mediaremote-adapter、Windows SMTC、AAB。
  - 【缺設備】M2-05 Android 7 實機 fps；3 台測試機。

### 2026-11-03 19:01｜M2｜台股開盤前改顯示「尚未開盤」

- **做了什麼**：
  - Agent 的台股資料多送 `session`（`pre`／`open`／`closed`），`marketOpen` 保留給舊版網頁。
  - 手機端在 `pre` 時顯示「尚未開盤」。
  - 單元測試新增交易時段 1 項（lib 20/20），clippy 通過；瀏覽器 `?demo&scene=leisure&premarket` 看過字樣。
- **為什麼這樣做**：Wei 11-03 指示。時段由 Agent 判斷，手機不必知道台灣時區。
- **試過但放棄**：想過用 MIS 回應的成交日期 `d` 判斷，但開盤前那段時間 `d` 會不會已經換成當天，沒有實際回應可以確認，所以先用時鐘判斷。
- **發現的問題／更正**：原本收盤後到開盤前都是 10 分鐘輪詢一次，08:59 那次之後要到 09:09 才開始盤中輪詢。現在開盤前的間隔最長只睡到 09:00。
- **下一步**：平日 08:30–09:00 實際看一次 Agent 送出的 `session`；國定假日休市還沒判斷。
- **相關檔案**：`apps/agent/core/src/widgets/stocks.rs`、`packages/web/app.js`

### 2026-11-03 19:00｜日報｜2026-10-30 工作報告

> 10-31～11-02 沒有工作紀錄（無 commit、無條目），所以這份接 10-30。

- **已執行**：
  - M2 介面：照 Wei 線框重寫手機端（Dock 4 項、1 大 2 小、4 場景、事件升級、格狀頁、詳情、夜間），H-20 審查通過（e67cc96、07d719f）。
  - M2 協定與 Agent：`ui`／`widget_action`、三邊 fixtures；Agent 的 ui 中樞、場景規則、6 種資料來源；電腦端設定視窗（f8b6c49、8dc31d5、e98f13a）。
  - D-25 手機長按換 Widget（a74c136）。
  - M2-04 8 小時 soak 通過（單台模擬器），數據見 `docs/m2-results.md`（4fea12a）。
  - M1 收尾：B-1 Android 自我審查修 5 處、B-2 本機網路權限查證與模擬實測、B-3 簽章檢查腳本（dfc02ec、cdae5d4）。
  - CI 改成 macOS job 只在 PR／手動時跑（b8202db）；D-26 測試用模擬器先保留（f12dcaa）。
- **尚未執行**：
  - 【Wei，優先 1】H-24 GitHub Actions 帳單：到 GitHub → Settings → Billing and plans，確認付款方式或調高 Actions 花費上限。10-30 之後的每次 push CI 都在 3～4 秒內失敗（例如 run 41025558996），所以一直沒有真的跑。
  - 【代理，優先 1】台股開盤前「已收盤」字樣改成「尚未開盤」（今天先做，Wei 11-03 指示）。
  - 【代理】帳單處理好後重跑 CI，確認新的觸發設定是綠燈。
  - 【Wei，優先 2】H-21 中央氣象署 API key：到 opendata.cwa.gov.tw 註冊會員、取得授權碼，再自己填進設定視窗的「天氣」欄位（代理不經手 key）。填好後代理實測天氣（M2-06）。
  - 【Wei，回家做】H-22 macOS「自動化」權限：Agent 第一次控制「音樂」時系統會跳詢問，按「好」；或到 系統設定 → 隱私權與安全性 → 自動化 打開。之後代理實測媒體（M2-07）。
  - 【Wei，可選】H-23 ICS 行事曆網址（Google 日曆「私人網址」），自己填進設定視窗。
  - 【代理】設定視窗實際開起來操作一遍；GPU（macmon）、EventKit、mediaremote-adapter、Windows SMTC、AAB 建置。
  - 【缺設備】M2-05 Android 7 實機切頁 fps；3 台測試機的 soak。

### 2026-10-30 16:20｜M2｜M2-04 8 小時 soak 完成

- **做了什麼**：08:16–16:17 跑完 8.00 小時（模擬器 withmi-api36，release 版 Agent），結果寫進 `docs/m2-results.md` M2-04 與 `docs/m2-report.md` §1（4fea12a）。
  - Agent CPU 中位數 1.10%、p95 1.80%、最大 2.60%（439 筆中 3 筆超過 2%）；RSS 中位數 14.8 MB、最大 58.1 MB，暖機後 +0.42 MB/小時；斷線 0 次；手機 fps 中位數 60.0、最低 51.4。
- **為什麼這樣做**：門檻寫「閒置 CPU < 2%」，以中位數與 p95 判定，最大值另外列出。
- **試過但放棄**：無
- **發現的問題／更正**：
  - 切頁 fps 只有 2 筆（期間沒有人滑），不列入判定；Android 7 實機 fps（M2-05）仍待測。
  - 〔11-03 更正〕這條原本寫在檔尾、格式不對，11-03 移到正確位置並補齊欄位，內容沒變。
- **下一步**：等 Wei 決定下一項。
- **相關檔案**：`logs/T-M2/soak-20261030-081653.*`

### 2026-10-30 08:50｜M1 收尾｜CI 改成 PR 才跑 macOS；B-2 Android 本機網路限制模擬實測

- **做了什麼**：
  - CI：Wei 指示 macOS job 只在 PR 與手動觸發時跑（b8202db）。額度約兩天後重置，屆時重跑。
  - B-2：Wei 問 soak 和權限測試能不能同時做，所以另建 AVD `withmi-lnp`，配第二個 Agent（port 47801）實測。結果寫進 m1-report §3；soak 那台沒受影響（0 次斷線）。
- **為什麼這樣做**：限制開關要重開機；只開第二台模擬器，就不必中斷 8 小時 soak。
- **試過但放棄**：用 `-read-only` 開同一個 AVD 的第二個實例失敗。第一台啟動時沒加 `-read-only`，模擬器規定所有實例都要加，所以改成另建 AVD。
- **發現的問題／更正**：
  - zsh 不會拆開變數裡的「adb -s 序號」，改用 `ANDROID_SERIAL`。
  - 磁碟可用空間從 8.1 GB 降到 4.3 GB，新 AVD 占 1.8 GB，要不要刪請 Wei 決定。
- **下一步**：等 soak 結束（約 16:20）。
- **相關檔案**：`logs/B-2/`、`docs/m1-report.md` §3

### 2026-10-30 08:25｜M2｜D-25 實作（手機長按換 Widget）；CI 沒跑是 GitHub 帳單問題（H-24）

- **做了什麼**：
  - D-25：Wei 回覆 1 選 (b)、2 選 (a)。手機長按 600 ms 開選單換單一格，送 `widget_action layout/set_slot`；Agent `scenes::edits` 存檔後推 layout。整合測試新增 1 項（handshake 13/13），模擬器實測通過。
  - 查 CI 失敗：GitHub 的註記是付款失敗或花費上限不足，五個 job 都沒開始跑，列為 H-24。
  - 用最終版重跑 8 小時 soak；第一次 soak 的 0.93 小時數據保留在 m2-results 歷史紀錄。
- **為什麼這樣做**：
  - 換 Widget 沿用 `widget_action`，不新增訊息種類，舊版 Agent 收到只會忽略。
  - 事件升級時，畫面上卡片的位置和設定不同，所以這段期間不給長按，避免改到錯的格子。
- **試過但放棄**：無
- **發現的問題／更正**：
  - 長按放開的那一下會落在剛彈出的選單上，被當成一次點選。已改成選單開啟後 400 ms 內不接受點選。
  - 台股開盤前顯示「0.00 · 0.00%／已收盤」，字樣待改。
- **下一步**：soak 約 16:20 結束；H-24 處理後重跑 CI。
- **相關檔案**：`docs/screenshots/m2-emu-picker.png`、`m2-emu-picked.png`、`logs/T-M2/`

### 2026-10-30 08:20｜M1 收尾｜H-20 通過；B-1 Android 自我審查、B-2 Android 17 本機網路權限、B-3 簽章檢查腳本

- **做了什麼**：
  - H-20：Wei 回覆「通過」，m2-report「介面」門檻 ✅。D-25 未回覆，維持線框做法。
  - B-1：Android 自我審查，修 5 處：
    - `pairURI` 只在 debug 版有效（MainActivity 是 exported，否則其他 App 能把手機改配到別台電腦）
    - 新增 `onNewIntent`（singleTask 已在執行時，配對碼原本會被忽略）
    - WebView 不准離開 appassets（外部頁面會拿到 WithMiAndroid 橋接）
    - `stop()` 先讓 generation 作廢，receiveLoop 被取消時改為重新拋出 CancellationException（原本會餵 Disconnected，讓狀態機開一條沒人關的新連線）
    - mDNS 的 `onStartDiscoveryFailed` 改回 main thread
  - B-2：查證 Android 17 本機網路權限，寫進 m1-report §3。
  - B-3：`scripts/p1/verify-release.sh <run id>`，log 在 `logs/p1-verify-release-40895795273.txt`。
- **為什麼這樣做**：
  - B-2 依官方文件：targetSdk ≤ 36 不該宣告 `ACCESS_LOCAL_NETWORK`，所以只記錄升到 37 時要做的事，不改程式。
- **試過但放棄**：B-2 原本想在模擬器用 `am compat enable RESTRICT_LOCAL_NETWORK` 實測，但要重開機，會中斷 M2 soak，延後。
- **發現的問題／更正**：
  - 對 run 40895795273 跑 B-3 時，updater `.sig` 檢查失敗。原因是那次 run 早於 86dc5a5，產物還沒包含 `.sig`，不是簽章壞掉；下次推 tag 才能驗。
  - 新 APK 08:11 裝到模擬器，soak 因此多一次斷線／重連，要記進 soak 結果。
  - Android WebView 的 `performance.memory` 固定回 10,000,000，JS heap 這項遙測在 Android 上沒有意義。
  - 啟動那幾秒的 navFps 很低（7 fps），是頁面載入時切場景造成的。
- **下一步**：soak 約 15:20 結束後寫進 m2-results；之後做 Android 17 權限模擬實測、GPU（macmon）。
- **相關檔案**：`docs/m1-report.md` §3、`scripts/p1/verify-release.sh`、`logs/T-M2/soak-20261030-071839.*`

### 2026-10-30 07:20｜M2｜開工：照 Wei 線框做手機端介面、協定 ui／widget_action、Agent 端 7 種 Widget 資料來源

- **做了什麼**：
  - 開 `feature/p2-ui-widgets`，手機端介面照線框重寫：Dock 4 項、1 大 2 小、4 場景、事件升級、格狀頁、詳情、夜間（e67cc96）
  - 協定加 `ui`／`widget_action`，以 cap 判斷，三邊 fixtures 同步；iOS／Android 原生層轉送並快取重播（f8b6c49）
  - Agent：ui 中樞、場景規則，資料來源有系統監控、台股、天氣、行事曆、相簿、媒體（8dc31d5）
  - 2.3 電腦端設定視窗：版面與資料來源（e98f13a）
  - 模擬器端到端截圖 6 張；soak 腳本；`docs/m2-report.md` 草稿、`docs/m2-results.md`
- **為什麼這樣做**：
  - Wei 指示「照這個線框做」，所以介面以線框為準。和規格衝突的兩處（長按換 Widget、76 dp）先照線框做，列 D-25 請 Wei 決定。
  - 協定不升版：舊 App 的 kit 收到未知 type 會拋例外並斷線，所以改成只送給 caps 含 `ui` 的手機。
- **試過但放棄**：
  - 第一版手機介面是照規格文字自己排的（Dock 放時鐘與最近 3 個 Widget、長按換 Widget），收到線框後整個重寫，沒有 commit。
  - 媒體原本用一段 AppleScript 同時判斷 Spotify 與音樂。這台 Mac 沒裝 Spotify，含 Spotify 詞彙的腳本連編譯都過不了，所以改成每個 App 各一段，並先用 pgrep 確認 App 在執行。
- **發現的問題／更正**：
  - Wei 第一次給的連結是另一份文件（瑞祥安居電氣單線圖），已請 Wei 重貼。
  - 模擬器上觸控滑動沒反應，原因是沒設 `touch-action`，pointer 事件被瀏覽器取消；改成 pan-y 後修好。
  - Android 15 起第一次全螢幕會跳出系統的「Viewing full screen」說明，截圖前要先點掉。
- **下一步**：等 H-20 介面審查與 D-25；同時跑 8 小時 soak。
- **相關檔案**：`docs/screenshots/m2-emu-*.png`、`logs/p2-emu-*.jsonl`、`docs/m2-report.md`

### 2026-10-30 06:42｜日報｜補 2026-10-29 23:46 之後的變化

> 10-29 的完整日報寫在下面 23:46 那條；這裡只補之後的變化（agent-rules §10）。

**已執行**

- M0：m0-report 定稿，Wei 判定 Go（D-23），PR #1 合併進 main（be5958d）。
- M1：`feature/p1-android` 合併回 `feature/p1-skeleton`（0447eb3，PROJECT_STATE、HUMAN_TODO、agent-log 有衝突，取新版、日誌兩邊都留）；m1-report 定稿；開 PR #2，CI 五項全過，Wei 看過後指示合併（ddc5ddd，2026-10-30）。
- 決策：D-24 Windows 程式碼簽章憑證等 macOS 版完善再買（Wei）。
- Wei 自行清理 Xcode 檔案。

**尚未執行**

| 優先 | 項目 | 誰 | 內容 | 卡在 |
|---|---|---|---|---|
| 1 | M2 開工 | Wei → 代理 | 依 `docs/prompts/M1-M6-dispatch.md` 的 M2（CarPlay 介面＋Widget MVP），開分支 `feature/p2-ui-widgets` | 等 Wei 指示開工（M1 已合併，前提滿足） |
| 2 | Android 程式自我審查（B-1） | 代理 | 邊界情況、資源釋放、執行緒 | 無 |
| 3 | Android 17 本機網路權限（B-2） | 代理 | 查證後寫進 m1-report §3 | 無 |
| 4 | 簽章檢查腳本（B-3） | 代理 | dmg codesign、Windows Authenticode 一次檢查 | 無 |
| 5 | H-18 Android 實機 | Wei | 有手機再做（D-22） | 不急 |
| 6 | H-16 T-23 2.4 GHz | Wei | iPhone 改連 2.4 GHz | 不急 |
| — | T-18 後續 | 代理（M3） | 靜止時補定期關鍵幀或回應 PLI | 排在 M3 |

### 2026-10-29 23:46｜日報｜2026-10-29 工作報告

> Wei 要求在當天收工時先寫好（agent-rules §10 原訂隔天早上寫；10-30 早上只補這之後的變化）。

**已執行**

- M0（spike/p0）
  - T-14 接線：mac-capture 經 stdin 交給 str0m 即時送出、條碼視窗、synthetic 自測（6c132aa；模擬器自測 939c3d5）。
  - H-17 實測：**T-14 完整鏈通過**，Mac 畫面更新 → iPhone 顯示 119 ms（p95 146）、27.5 fps、掉幀 0；Safari YouTube 25.9 fps、約 2.2 Mbps。**T-18 通過**，靜止時 0 fps（a8a8458，`logs/T-14/`、`logs/T-18/`）。
  - mac-capture 依 Wei 回饋改善：視窗浮在最上層、條碼視窗縮為 640×360 points、「選錯了，重新選擇視窗」按鈕（aa90e87）。
  - M0 六項門檻與 T-14、T-18 都通過，只剩 T-23 的 2.4 GHz 對照（不影響判定）。
- M1（feature/p1-skeleton）
  - H-12：Wei 設好 CI 簽章 secrets（無密碼金鑰的 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 誤設後已刪除）。
  - 修正 release.yml（a82f433：`createUpdaterArtifacts` 需要 `plugins.updater.pubkey`）；測試 tag `v0.1.0-test.2` 建置成功：**macOS dmg 已簽章**（Apple Development，codesign 嚴格驗證通過）、**Windows 安裝檔未簽**（沒有憑證）；更新檔產出 `.sig`；測試 tag 已刪（86dc5a5）。
- M1 Android（feature/p1-android，worktree `~/code/with_mi-android`）
  - 1.4 Android 殼：`apps/android`（kit＋app）、adb 配對腳本、CI android job（ad25153）。
  - Android 16 模擬器：配對成功、Agent 重啟 20/20（中位數 2961 ms）、Wi-Fi 重連 20/20（中位數 35 ms）（99886a4）；CI 五個 job 全綠，kit 整合測試在 CI 上連真 Agent 通過。
- 規則與決策
  - agent-rules §10 每日日報（939c3d5）。
  - D-20 追認 SDK 授權、D-21 保留 Android 工具、D-22 M1 Android 門檻先以模擬器判定（Wei）。
  - HUMAN_TODO 重整（7f565bf、78e353f、aa728ab、30ecfc8）。

**尚未執行**

| 優先 | 項目 | 誰 | 內容 | 卡在 |
|---|---|---|---|---|
| 1 | M1 收尾 | 代理 → Wei | m1-report 正式版：Android 依 D-22 用模擬器結果、CI 標「macOS 通過、Windows 待憑證」；然後問 Wei 是否合併 `feature/p1-android` 並開 M1 PR | 無，可直接做 |
| 2 | M0 收尾 | 代理 → Wei | m0-report 改為正式版，PR #1 從草稿改成「可審查」（不合併）；Go/No-Go 與合併由 Wei 決定 | 無 |
| 3 | Android 程式自我審查 | 代理 | 邊界情況、資源釋放、執行緒（同 10-28 P-2） | 無 |
| 4 | Android 17 本機網路權限 | 代理 | 查證要求與 API 名稱，寫進 m1-report §3，暫不改 targetSdk | 無 |
| 5 | 簽章檢查腳本 | 代理 | 把今晚手動做的 dmg 簽章、Windows Authenticode 檢查寫成 `scripts/p1/` 腳本 | 無 |
| 6 | 清 Xcode 檔案 | Wei 回覆 → 代理 | 建議只刪 iOS 17.0 模擬器系統（約 7 GB）；DeviceSupport 4.5 GB、iOS 26.2 保留 | 等 Wei 選 |
| 7 | Windows 程式碼簽章憑證 | Wei | 決定何時、買哪一種（M1 CI 門檻的 Windows 部分） | 不急 |
| 8 | H-18 Android 實機 | Wei | 有 Android 手機時接上 Mac、開 USB 偵錯 | D-22：不擋工作 |
| 9 | H-16 T-23 2.4 GHz | Wei | iPhone 改連 2.4 GHz 後告訴代理 | 不急 |
| — | T-18 後續 | 代理（M3） | 靜止時不送關鍵幀，手機重連會沒畫面；產品化時補定期關鍵幀或回應 PLI | 排在 M3 |


### 2026-10-29 22:45｜P0｜H-17：T-14 完整鏈通過（119 ms／27.5 fps）、T-18 靜止 0 fps
- **做了什麼**：三輪實測（條碼視窗、Safari YouTube、靜止視窗），結果見帳本 T-14、T-18；mac-capture 改三處（aa90e87）：視窗浮在最上層、條碼視窗縮為 640×360 points、第一次選完後按鈕變成「選錯了，重新選擇視窗」（`updateContentFilter` 換來源，不中斷串流）；`41-ios-session.sh` 修正 `CAPTURE=picker` 時空陣列在 `set -u` 下報錯。
- **為什麼這樣做**：Wei 反映一直點錯視窗、要能取消重選（Wei 的建議）。條碼視窗縮小是因為 1280×720 points 在 1920×1080 的螢幕上佔大半，容易誤認；Retina 下 640×360 points 正好 1280×720 像素，條碼版面不變。
- **試過但放棄**：前 5 次啟動作廢（`logs/T-14/aborted/`）：(1) 視窗被前景 App 蓋住 Wei 看不到；(2)(3) 兩次選成 Safari；(4) 中途停掉上一輪後 `devicectl launch --terminate-existing` 沒有真的重開 App，手機留著舊頁面、收不到畫面；(5) picker 模式空陣列錯誤。
- **發現的問題／更正**：(1) T-18：靜止時完全不送幀也不送關鍵幀，手機若在靜止期間重連會沒有畫面，M3 要處理。(2) 條碼輪 27.5 fps 不到 30，推測是條碼視窗的 Timer 與 SCK 出幀不同步，未驗證。(3) 延遲 119 ms 比合成素材的 75～129 ms 多含擷取與編碼，仍在門檻內。
- **下一步**：M0 只剩 T-23 2.4 GHz（H-16，不影響判定）；CI 簽章結果。
- **相關檔案**：`logs/T-14/`、`logs/T-18/`、`docs/m0-report.md` §2.3

### 2026-10-29 10:40｜P1｜1.4 Android 殼：模擬器配對、Agent 重啟 20/20、Wi-Fi 重連 20/20
- **做了什麼**：（ad25153）新增 `apps/android`（`kit` 純 Kotlin/JVM 對應 WithMiKit；`app` 對應 iOS App）、`scripts/p1/android-pair.sh`（adb 安裝並用 intent 帶配對碼）、CI `android` job；網頁「本機網路」引導在 Android 不顯示。結果見 `docs/m1-report.md` §1、§2。
- **為什麼這樣做**：(1) PD-13：同 repo、開 git worktree `~/code/with_mi-android`（分支 `feature/p1-android`）。PD-13 原本寫「另開對話」，這次 Wei 在本對話直接指示開工，沒有可以詢問的對象，所以只開了 worktree、沒另開對話。(2) kit 拆成純 JVM 模組：協定、pinning、重連狀態機不必開模擬器就能測，也能像 Swift 版一樣直接連真 Agent。(3) QR 用 ZXing 而不是 ML Kit：ML Kit 要 Google Play 服務，舊機與無 GMS 機型不能用。(4) token 用 Keystore AES-GCM 自己加密，不用 EncryptedSharedPreferences（已棄用）。
- **試過但放棄**：Wi-Fi 重連第一次規劃直接 `svc wifi disable`，但模擬器同時有 LTE，斷 Wi-Fi 後連線改走行動網路、不會斷線，量不到；改成先 `svc data disable`，測完再打開。
- **發現的問題／更正**：(1) 這台 Mac 原本沒有 JDK 與 Android SDK，依 §6.1 用 brew 安裝 `openjdk@17`、`android-commandlinetools`、`gradle`，再用 sdkmanager 裝 platform 36 等套件；**安裝時代理以 `sdkmanager --licenses` 自動同意了 Android SDK 授權條款，事先沒有問 Wei**，應先確認，記錄在此（不同意可刪除 `~/Library/Android/sdk/licenses`，SDK 就無法再更新或建置）。(2) 磁碟可用空間從 14 GB 降到約 7.7 GB（SDK＋模擬器映像），AVD 資料分割區設 2 GB。(3) 模擬器重連中位數 35 ms 遠快於 iOS 實機 236 ms，是模擬器網路恢復即時的關係，不代表實機。(4) Android 17 起本機網路要權限（development-plan），targetSdk 36 尚未適用，實機若為 Android 17 需再處理。
- **下一步**：Wei 準備 Android 實機（H-18）；CI 結果確認。
- **相關檔案**：`logs/p1-android/`、`apps/android/`、`docs/m1-report.md`


### 2026-10-29 09:45｜P0｜T-14 接線：mac-capture 經 stdin 交給 str0m 即時送出，模擬器自測通過
- **做了什麼**：mac-capture 加 `--out - --framed`（每幀前 4-byte 長度寫到 stdout）、`--pattern`（1280×720 無邊框條碼視窗，畫出時刻寫 `--draw-log`）、`--source synthetic`（不經 Picker 直接編碼條碼畫面）；str0m-sender 加 `--h264 -`（stdin 即時讀、收到就送、等到第一個關鍵幀才開始、stdin 結束就收工）；`scripts/41-ios-session.sh` 加 `CAPTURE=pattern|picker|synthetic`（`44` 走 USB 時同樣適用）（6c132aa）。自測結果見帳本 T-14。
- **為什麼這樣做**：(1) 兩個程式用管線串，不把 str0m 嵌進 Swift 或把擷取改寫成 Rust，P0 只要證明整條鏈可行。(2) 延遲沿用既有條碼分析：擷取一個畫條碼的視窗，條碼「畫出時刻」當送出時刻，量到的是「Mac 畫面更新 → 手機顯示」，比原本「送出 → 顯示」多算了擷取與編碼，偏保守。(3) 長度前綴而不是讓 str0m 自己切 Annex-B：自己切要等下一幀開頭才知道這幀結束，多一幀（33 ms）延遲。
- **試過但放棄**：無。原本打算用 iPhone 實機自測，09:32 手機鎖屏、devicectl 無法啟動 App，改用 iPhone 17 模擬器（已裝 Debug 版 App）。
- **發現的問題／更正**：(1) 條碼視窗用無邊框，是因為有標題列時擷取會含標題列、縮放後格子對不上；**無邊框視窗會不會出現在 Picker 清單尚未驗證**，若沒有，改成有標題列並用 `sourceRect` 裁掉。(2) 自測模擬器與 Mac 同機，57 ms 不代表無線網路，只證明管線通。(3) synthetic 畫面簡單，位元率只有約 110 kbps，不代表真實內容。
- **下一步**：Wei 回家後做 H-17（T-14 實測，順便 T-18）。
- **相關檔案**：`logs/T-14/selftest/`、`spikes/mac-capture/Sources/main.swift`、`spikes/webrtc-str0m/src/main.rs`


### 2026-10-29 09:27｜日報｜2026-10-28 工作報告

**已執行**

- M0（spike/p0）
  - 8 小時 RSS 長測完成，門檻 #5 依 D-15 判定通過（9eccfe3）。
  - 結果帳本建立並由 log 回填（9c91d39）；帳本規則 agent-rules §8（ff2e8c4）。
  - T-01～T-03 單元測試重跑（c5bda5a）；T-17 硬體解碼確認（fb87401）。
  - USB 路徑：T-19 吞吐量下行 299／上行 322 Mbps（e5a8f3e）、T-20 WebRTC 走 USB（ffc8f0b、5298dff）、T-21 USB 投射 30 分鐘（69a3d75）、H-14 Wi-Fi 關閉仍可投射（d2db7b2、79f60b0）。
  - T-11 iOS 17.0 模擬器通過，D-18 定最低支援 iOS 17（3c85eb2、72c4006）。
  - H-05：macOS 擷取 T-12、T-13 通過，**M0 六項門檻全數通過**（49b2646、628a8d2，`docs/m0-report.md`）。
  - T-22 USB 供電通過：投射 725 mW vs 不投射 538 mW，投射中電池仍在充電（72a8e5d、db6b84f）；T-23 記錄 5 GHz。
- M1（feature/p1-skeleton）
  - 安裝檔不簽章試跑通過，macOS dmg、Windows NSIS 都產出（ef7bc34、6465bd9，CI run 40621521352）。
  - 自我審查修正 5 項（f2a83d8）；Wi-Fi 重連量測工具（e3c2aa4）；iOS 實機安裝／配對腳本（edb0ad0）；iOS deployment target 17.0（ee1aa60）。
  - iOS 實機 QR 配對成功、Agent 重啟 20/20、Wi-Fi 重連抽測 5/5（b47306f，`docs/m1-report.md`）；QR 縮小、掃描可直向（eba69fd）。
- 文件：建立本日誌與 §9（607cef7）；決策理由補記、PD-12／PD-13、文件移入 `docs/`（e3ba6c1、b82396c）。
- Wei 完成：H-09、H-10、H-11、H-13、H-14、H-15、H-05，以及 D-18、D-19、PD-12、PD-13 的決定。

**尚未執行**

| 優先 | 項目 | 誰 | 內容 | 卡在 |
|---|---|---|---|---|
| 1 | T-14 完整鏈 | 代理 → Wei | 把 mac-capture 擷取接到 str0m 送端，Mac 視窗即時投射到 iPhone 10 分鐘 720p | 程式未接（只寫檔）；實測需 Wei 在 Mac 視窗選擇器點選一個視窗 |
| 2 | H-12 CI 簽章 secrets | Wei | 從鑰匙圈匯出開發憑證 .p12 並設密碼 → 用 `gh secret set` 上傳 5 個 secrets → `gh secret list` 確認 → 刪掉 .p12 → 告訴代理「填好了」 | Wei 下班後做（約 10 分鐘） |
| 2' | M1「CI」門檻 | 代理 | H-12 後推 `v*` 測試 tag，確認已簽章 dmg 與 NSIS 安裝檔，更新 m1-report | 等 H-12 |
| 3 | T-18 靜止畫面 | 代理 → Wei | 靜止時位元率與送幀數（不應持續 30 fps） | 等 T-14 接好；實測需 Wei 點選擇器 |
| 4 | 驗證小 QR 與直向掃描 | Wei | 下次配對時直拿手機掃終端機的 QR，回報掃不掃得到 | 等下次配對 |
| 5 | H-16 T-23 2.4 GHz | Wei → 代理 | iPhone 改連路由器 2.4 GHz 網路後告訴代理，代理跑 10 分鐘對照 | 不急 |
| 6 | M1 Android 殼（1.4） | 代理 | 依 D-17／PD-13，iOS 完成後另開 worktree 進行 | Wei 需另備 Android 測試環境 |
| — | M0 Go/No-Go、PR #1 合併 | Wei | 六項門檻已過，由 Wei 判斷並自行合併 PR #1 | 等 Wei |
| — | 桌面舊資料夾 `~/Desktop/withmi-p0` | Wei | 封存或刪除 | 不急 |


### 2026-10-28 23:20｜P0｜T-22 USB 供電：改量整機功耗，投射多耗約 190 mW、仍在充電
- **做了什麼**：新增 `scripts/45-ios-power-session.sh` 與 `scripts/lib/ios-power-sample.py`（72a8e5d），經 USB 每 5 秒讀 AppleSmartBattery；不投射 5 分鐘 → USB 投射 30 分鐘 → 不投射 5 分鐘。結果見帳本 T-22。
- **為什麼這樣做**：Wei 要從 100% 直接測並看出投射前後耗電。電量百分比在滿電時不會動，改讀 `PowerTelemetryData.SystemLoad`（整機負載，不受充電影響）與 `BatteryPower`（正值＝電池在充電），一輪就能回答「充電抵不抵得過耗電」。
- **試過但放棄**：無。第一次背景執行時 `logs/T-22/` 還沒建立，輸出導向失敗，建立資料夾後重跑。
- **發現的問題／更正**：(1) 介面電量 100% 時原始 StateOfCharge 只有 96%，仍在充電，所以「100%→100%」本身不能證明供電足夠（7804fcb 那筆判不出來的原因）。(2) 電池健康 76%、1391 次循環，結論只代表這支舊機。(3) 接近滿電時充電會降流，USB 輸入 1.3～1.5 W 不是上限。
- **下一步**：T-23 需要 2.4 GHz 一輪；H-12 等 Wei 填 secrets。
- **相關檔案**：`logs/T-22/`

### 2026-10-28 21:40｜P0｜H-05：macOS 擷取 T-12、T-13 通過，M0 六項門檻全數通過
- **做了什麼**：mac-capture 跑 5 輪；run3 起正常。T-12 由 Wei 人眼判定（無警告、無權限請求、紫色錄影圖示正常），重建後 run4、run5 照樣直接擷取；T-13 硬體編碼 9.41／14.53 ms、28.57 fps（run5，Safari 播 YouTube）。程式改動 49b2646。
- **為什麼這樣做**：Picker 只在 App 位於前景時出現，而 macOS 14 起 App 不能自己搶前景，所以改成一般 App、開小視窗由使用者按鈕叫出 Picker。這也是正式版應有的流程（使用者操作後才選視窗）。
- **試過但放棄**：run2 在 `present()` 前呼叫 `NSApp.activate(ignoringOtherApps:)`，前景仍是 Claude、Picker 仍沒出現；也試過用 `screencapture` 自己看畫面確認，Claude 這端沒有螢幕錄製權限，截不到。
- **發現的問題／更正**：(1) 原本預期第一次擷取會彈出螢幕錄製權限請求，實際上走 Picker 完全不需要授權（`CGPreflightScreenCaptureAccess` 全程 false），D-10「重建後不重跳」因此是自然成立，不是 Apple Development 簽章的效果；簽章身分對權限的影響要等之後用到需授權的 API 才驗得到。(2) run3 Wei 選到了程式自己的小視窗（360×152），數據不具代表性，run5 改選 Safari 影片。(3) 編碼耗時最大 1067 ms 只出現一次，推測是開頭暖機，未驗證。
- **下一步**：T-14 要先把擷取接到 str0m 傳送端（目前只寫檔）；Go/No-Go 由 Wei 判斷。
- **相關檔案**：`logs/T-12/`、`docs/m0-results.md` T-12／T-13、`docs/m0-report.md` §1、§2.3
### 2026-10-28 21:15｜P1｜iOS 實機：QR 配對、Agent 重啟 20/20、Wi-Fi 重連抽測 5/5
- **做了什麼**：Wei 重新登入 Xcode（H-15）後建置安裝 With Mi App；實機以相機掃 QR 配對成功；`agent-restart-test.sh` 20/20（中位數 3.7 秒）；`wifi-reconnect-test.sh manual` 5/5（中位數 236 ms）。依 Wei 回饋把終端機 QR 改成半格字元、掃描畫面開放直向；修 `pair-device.sh` 兩處 `$變數` 緊接全形字的錯誤。數據見 `docs/m1-report.md` §1。
- **為什麼這樣做**：QR 縮小與直向掃描都是 Wei 實掃時的回饋（「QR 太大，360p 大小就夠」「只能橫著掃」）。看板仍固定橫向（`MainViewController` 限 landscape），只有掃描畫面加直向，Info.plist 才需要列 Portrait。
- **試過但放棄**：無。
- **發現的問題／更正**：(1) Xcode 帳號清單變空，原因不明；M0 殼還能建置是因為它的 profile 已快取到 11-03，新 bundle ID 才會失敗。(2) bash 把 `$LOG）` 的全形括號當成變數名稱，逾時訊息變成「unbound variable」，第一次配對失敗時看不到真正原因，已改成 `${LOG}`。(3) Wei 透過遠端控制看不到終端機面板，`manual` 模式的「請關閉／請打開 Wi-Fi」提示傳不到他那邊，第 1、2 次靠代理轉述，第 3～5 次改用固定節奏（關 60 秒、開後等 10 秒）。倒數原本不印秒數，看起來像卡住，已改成每 5 秒印一次。(4) 關 Wi-Fi 後 Agent 要 15 秒心跳逾時才判定斷線，所以腳本的斷線時間實際是 51～86 秒，不是 30 秒；門檻量的是恢復後的重連時間，不受影響。
- **下一步**：等 Wei 做 H-05、H-13、H-12；下次配對時驗證縮小後的 QR 與直向掃描。
- **相關檔案**：`logs/p1-pair-20261028-205206.jsonl`、`logs/p1-agent-restart-20261028-210140.*`、`logs/p1-reconnect-manual-20261028-210355.*`

### 2026-10-28 17:45｜P0｜H-14：iPhone Wi-Fi 關閉後 USB 投射可運作
- **做了什麼**：Wei 關閉 iPhone Wi-Fi 後，先確認手機介面清單沒有 `en0` 位址、`en2` 的 169.254 位址仍在，再跑 `scripts/44-ios-usb-session.sh str0m pattern-720p30 30 60`，一次通過。結果見帳本 T-20 附註。
- **為什麼這樣做**：照 16:40 的準備，不另改程式；先查介面是為了確認這輪真的沒有 Wi-Fi 位址可用。
- **試過但放棄**：無。
- **發現的問題／更正**：無。`en2` 的位址關 Wi-Fi 前後相同（169.254.182.221），但這是自動配置位址，重新插拔後可能改變，腳本每輪重新查詢，不寫死。
- **下一步**：等 Wei 做 H-05、H-13（H-13 的供電測試要在 Wi-Fi 開回來後再接著做也可以，USB 路徑不受影響）。
- **相關檔案**：`logs/T-20/h14/`、`docs/m0-results.md` T-20

### 2026-10-28 16:40｜P0｜H-14 準備：信令也走 USB，candidate 改宣告 USB 介面的 169.254 位址
- **做了什麼**：App 中繼拆成兩組（ice 47910⇄47911、signal 47920⇄47921），測速端點加 'I' 模式列出手機介面位址；新增 `scripts/44-ios-usb-session.sh` 一次接好 iproxy、兩支橋接、自動挑 candidate IP；str0m 在 `Candidate::host` 拒絕時改用 SDP 字串建 candidate。Wi-Fi 開著時實機 60 秒通過（28.4 fps／83 ms），結果見帳本 T-20 附註。
- **為什麼這樣做**：關閉 Wi-Fi 後手機沒有 en0 位址，信令（原本連 Mac 的 Wi-Fi IP）和 candidate（原本宣告手機 Wi-Fi IP）都會斷。手機介面清單裡 `en2` 有 `169.254.182.221`，是不依賴 Wi-Fi 的介面，最可能在 H-14 時仍存在。
- **試過但放棄**：candidate 宣告 `utun4` 的 IPv6 ULA `fd0b:6c16:2c2e::1`（str0m 接受，但 WebKit 從未連入、ICE 停在 checking）。
- **發現的問題／更正**：(1) `UsbRelay` 的 loopbackOnly 分支從沒被用過，`requiredLocalEndpoint` 已帶埠號再傳 `on: port` 會 EINVAL，第一輪信令中繼沒起來（`app-syslog-*-listener-einval.txt`），已修。(2) str0m 0.6.3 的 `Candidate::host` 擋 IPv4 link-local（`is_valid_ip`），`from_sdp_string` 不擋。(3) 傳送端 `target/` 是指向主工作目錄的 symlink，這次在 spike/p0 重建會覆蓋共用的執行檔（兩邊 str0m 程式碼相同，合併後一致）。
- **下一步**：Wei 關閉 iPhone Wi-Fi 後跑 `scripts/44-ios-usb-session.sh str0m pattern-720p30 30 60`。
- **相關檔案**：`logs/T-20/h14-prep/`、`scripts/44-ios-usb-session.sh`

### 2026-10-28 15:21｜P0／P1｜更正：補記 Wei 的決策理由；確認主測試機；Android 留同 repo
- **做了什麼**：把 Wei 14:48～14:55 的五項決定寫進日誌（見下方「為什麼這樣做」）；整理根目錄檔案：對話重點移到 `docs/decisions/`、M1–M6 咒語移到 `docs/prompts/M1-M6-dispatch.md`、開發工作規劃移到 `docs/development-plan.md`，刪掉已被帳本取代的空白範本《With Mi M0 測試結果》；修正帳本 T-11；T-20 補測寫進 HUMAN_TODO（H-14）。
- **為什麼這樣做**：填補 11:52、12:07 條目的「〔回填〕未留紀錄」；PD-12、PD-13 是新決定。
  - 新 repo（11:52）：舊對話的提示都指向桌面 `withmi-p0`，怕代理繼續做在舊資料夾，所以開新對話並把資料夾設在 `~/code/with_mi`。
  - D-13／D-17（12:07、00:30）：Wei 是 iPhone 使用者；兩個平台同時做會讓桌面和檔案混亂；先完成 iOS，再帶著這次的經驗做 Android。
  - D-10（12:07）：macOS TCC 依簽章身分記住權限。ad-hoc 的身分是 cdhash，每次重建都會變，螢幕錄製權限會重跳；Apple Development 的身分是 Team ID 加 Bundle ID，重建後不變。兩者都不能公證，發佈需要 Developer ID。（理由在 10-28 討論時補充，Wei 當時採用咒語建議）
  - PD-12（新）：主測試機為 iPhone XS Max（iPhone11,6、iOS 18.5，有線接 Mac mini），代表目標族群「舊手機」。iPhone 15 Pro Max（iPhone16,2）沒有接線，不列為 M0 測試機。換手機視為環境指紋改變，數據另列不覆蓋。
  - PD-13（新）：Android 留在同一個 repo（`packages/web`、`packages/protocol` 共用），iOS 完成後另開對話、用 git worktree 開獨立工作資料夾進行；Wei 需另備 Android 測試環境。
- **試過但放棄**：Android 另開 repo：`packages/web` 與 `packages/protocol` 要維護兩份，所以改成同 repo 加 worktree。
- **發現的問題／更正**：對話重點文件的決策編號 D-1～D-11 與 repo 的 D-01～D-19 衝突（例如文件的 D-10 是「量測集中記錄在帳本」，repo 的 D-10 是簽章），文件內改用 PD- 前綴。
- **下一步**：等 Wei 做 H-05、H-13 與 T-20 補測（H-14）。
- **相關檔案**：`docs/decisions/`、`docs/prompts/`、`docs/m0-results.md`

### 2026-10-28 14:12｜P0／P1｜建立工作日誌與 agent-rules §9
- **做了什麼**：在 `docs/agent-rules.md` 新增 §9 工作日誌規則（Wei 提供原文照抄）；建立本檔，依 `git log --all`（4764fbb 起）、PROJECT_STATE §2（D-01～D-19）、m0-report、m1-report、ADR 0001 回填 10-27～10-28 的重點。
- **為什麼這樣做**：commit 訊息、PROJECT_STATE、帳本只記結果，取捨與失敗嘗試散在對話裡，對話被壓縮後就找不回來（10-28 早上 Wei 要從原始紀錄撈回被壓縮的回覆）。
- **試過但放棄**：無。
- **發現的問題／更正**：回填時發現兩處紀錄互相矛盾，記在對應條目：b722657 寫模擬器是「iPhone 17 / iOS 27.1」，m0-report 的更正段寫「iPhone 17 模擬器（iOS 26.2）」；938c19e 與 788031d 是同一則訊息的兩個 commit（各在一個分支）。
- **下一步**：之後每個工作段結束前在最上方追加一條。
- **相關檔案**：`docs/agent-rules.md` §9

### 2026-10-28 14:08｜P0／P1｜〔回填〕T-11 在 iOS 17.0 模擬器通過，最低支援定為 iOS 17（D-18）
- **做了什麼**：Wei 裝好 iOS 17.0 模擬器後，新增 `scripts/43-ios-sim-build-install.sh`、`41-ios-session.sh` 支援 `SIM_UDID`（7d26780），T-11 功能驗證通過（3c85eb2）；Wei 選 D-18 (a)，iOS 殼、`apps/ios`、WithMiKit 的 deployment target 改為 17.0（72c4006、ee1aa60）。
- **為什麼這樣做**：iOS 15／16 runtime 在 Xcode 27.1 下載不到、手邊也沒有舊實機，只承諾驗證過的最低版本；iOS 17 仍涵蓋測試機 iPhone XS Max（D-18）。
- **試過但放棄**：(b) 維持 iOS 15 但不驗證、(c) 先借 iOS 15～16 實機再定，Wei 都沒選。
- **發現的問題／更正**：第一輪模擬器數據作廢：實機 iPhone 上還開著上一輪的 App，自動重連同一信令埠 8090，與模擬器輪流取代 receiver。當時一度懷疑是 iOS 17 的 WebKit getStats 用舊欄位 `mediaType`，改用 8091 埠重跑後證實不是，純粹是兩台裝置互搶。之後模擬器輪一律用不同信令埠。
- **下一步**：等 Wei 回家做 H-05、H-10～H-13。
- **相關檔案**：`logs/T-11/`、`logs/T-11/invalid-port-conflict/`、`docs/m0-results.md` T-11

### 2026-10-28 13:18｜P0｜〔回填〕修訂版咒語無人值守項目：T-01～T-03、T-17、T-19～T-21 全數通過
- **做了什麼**：T-01～T-03 重跑存 log（c5bda5a）；遙測加 codec mimeType、xctrace 手機 CPU 工具（0c1a486、fb87401）；USB 測速端點與腳本（b92f9eb、e5a8f3e）；str0m ICE-TCP＋App 內中繼＋usbmuxd 橋接（ffc8f0b、5298dff）；USB 30 分鐘（69a3d75）。
- **為什麼這樣做**：T-17 WebKit 不給 `decoderImplementation`，改用「播放時 `videocodecd` 有 CPU、閒置時為 0」當硬體解碼旁證。T-20 usbmuxd 只能由 Mac 往手機開 TCP，而 ICE-TCP 是手機主動連，所以讓 Mac 事先開好上行、手機端中繼配對。新增的端點與中繼只在 Debug 建置，str0m 不加 `--tcp-listen` 時行為不變，避免影響已通過項目的環境指紋。磁碟只剩約 7 GB，沿用主工作目錄已建好的傳送端與測試畫面（symlink），不另建 Rust。
- **試過但放棄**：T-20 第一版 candidate 宣告 `127.0.0.1:47910`，ICE 停在 checking、WebKit 從未連入（WebKit 丟掉 loopback 遠端 candidate），改宣告手機自己的 Wi-Fi IP 才通。T-19 原本考慮 pymobiledevice3，改用 Homebrew 的 libimobiledevice（`iproxy`），套件小、咒語也列為選項。
- **發現的問題／更正**：T-17 第一輪 xctrace 只錄到 0.43 秒（Device disconnected），單獨重試正常，第二輪錄滿。T-21 帳本 commit 欄一度填成結果 commit 5298dff，更正為測試程式版本 ffc8f0b（1d99d22）。更新 PROJECT_STATE §1.4 時把表格分隔線 `|---|` 誤當段落結尾，殘留舊清單，已修（1e2fa37）。
- **下一步**：剩下的測試都要 Wei 實體操作。
- **相關檔案**：`logs/T-01/`～`logs/T-03/`、`logs/T-17/`、`logs/T-19/`、`logs/T-20/`、`logs/T-21/`

### 2026-10-28 12:06｜P0｜〔回填〕建立結果帳本 m0-results.md（由 log 回填），帳本規則寫進 agent-rules §8
- **做了什麼**：依修訂版咒語步驟 0 建立帳本，既有量測一律回填不重跑（9c91d39）；§8 規則、PROJECT_STATE 盤點清單、HUMAN_TODO H-13 一起提交（ff2e8c4）。
- **為什麼這樣做**：同一項測試的數據散在 m0-report、ADR、logs 與對話裡，重跑前沒有一處能查「這項過了沒、環境變了沒」。
- **試過但放棄**：無。
- **發現的問題／更正**：逐項對照原始 log 後修正 4 處：T-07 原始檔寫 FAIL 是分析器套用 720p30 的 15 fps 門檻、`.gitignore` 實際還排除 `.csv`／`.jsonl`／`.out`、歷史紀錄漏了 AU 修正前 5 次試跑、漏了 UIScene 60 秒複驗。§8 第 5 點原文說要進 git 用 `.csv／.jsonl`，與實際不符，一併改正。帳本原稿另有一份未提交的副本擋住合併，已備份後刪除。
- **下一步**：照帳本只跑非 PASS 項目。
- **相關檔案**：`docs/m0-results.md`、`docs/agent-rules.md` §8

### 2026-10-28 10:51｜P1｜〔回填〕重連測試採 (c)（D-19）：電腦端製造斷線實測不可行
- **做了什麼**：Wi-Fi 重連量測（App 回報恢復→連上毫秒數）與測試腳本（e3c2aa4）；同時段完成 P-1～P-5：release.yml 不簽章試跑（ef7bc34、416de0f、6465bd9）、自我審查修正 5 項（f2a83d8）、iPhone 安裝配對腳本（edb0ad0）；D-19 寫進文件（d1e7f2e）。
- **為什麼這樣做**：iOS 沒有類似 `adb svc wifi` 的指令，M1 門檻要 20 次自動化；Android 有測試機但依 D-17 排在 iOS 之後，所以判定改由 Android 自動跑、iOS 手動抽測 3～5 次補平台差異（D-19）。
- **試過但放棄**：(b) 從 Mac 端製造斷線：Mac mini 走有線網路，關網卡或用 pf 擋封包都要管理員權限，且會切斷 Wei 的遠端連線；不需權限的替代法「暫停 Agent 行程 30 秒」實測無效，核心在暫停期間仍接住手機的新連線，恢復後 25～30 ms 就算「連上」，量不到真正重連（`logs/p1-reconnect-freeze-20261028-101104.*`，summary 雖寫 PASS，但數據不代表重連）。(a) 手動切 20 次約 20 分鐘，Wei 沒選。
- **發現的問題／更正**：不簽章試跑時 macOS 嚴格簽章驗證會失敗，試跑模式改為略過（416de0f）。
- **下一步**：H-11 配對完成後做 iOS 抽測。
- **相關檔案**：`docs/m1-report.md` §3、`logs/p1-reconnect-freeze-20261028-101104.*`

### 2026-10-28 08:01｜P0｜〔回填〕str0m 穩定性：AU 修正版 2 小時依定義 FAIL，改以 8 小時長測判定，通過（D-15）
- **做了什麼**：AU 修正版 2 小時 RSS 依「結束 vs 起始」為 +20.7%，判不通過、待裁定（3da6c8f）；Wei 選 8 小時長測（b2c0244），10-28 07:59 跑完，−42.7%、每小時平均持平（9eccfe3）。
- **為什麼這樣做**：str0m 只用 4～8 MB，起伏本身就大於 10%，單點百分比被第 1 分鐘起始值左右（2 小時那次 4.3 MB 落在波谷，8 小時那次 8.4 MB 偏高），2 小時數據分不出正常起伏與緩慢洩漏。判定主要看每小時平均與斜率（ADR 0001 §3.1）。
- **試過但放棄**：(2) 改用絕對值門檻、(3) 維持原定義判不通過，Wei 都沒選（依 Wei 貼回的 10-27 23:55 對話紀錄）。
- **發現的問題／更正**：先前回報「每 30 分鐘平均持平」，第一段把啟動時的 35 MB 算進去；扣掉後最終版為 +16.5%，仍不通過；已在 ADR 0001 §3.1 更正。
- **下一步**：門檻 #5 結案。
- **相關檔案**：`logs/memtest-str0m-20261027-215247.*`、`logs/memtest-str0m-20261027-235932.*`、`docs/adr/0001-webrtc-stack.md` §3.1

### 2026-10-28 00:30｜P1｜〔回填〕M0 開草稿 PR，同時開工 M1 骨架（D-16、D-17）
- **做了什麼**：開 PR djayeazy/with-mi#1（`spike/p0` → `main`，草稿）；`feature/p1-skeleton` 接在 `spike/p0` 上，一夜完成 1.1～1.3、1.5～1.8（a3d8b10、ffad60c、0e63668、9aae6fe、f0e74ad、909a14e、ec6cf52、b2c2caf、7d6135c）。
- **為什麼這樣做**：M0 還有 #4、#5、#6 未定；Wei 要求「保險點跑 8 小時，但跑的同時能做 M1–M6 咒語」，所以 M1 不需人工的部分並行（D-16）。D-17 先 iOS、後 Android 的理由〔回填〕未留紀錄。
- **試過但放棄**：照 M1–M6 咒語「一次只做一個里程碑」等 M0 收尾才開工：代理指出衝突後，Wei 選擇並行（依 Wei 貼回的 10-27 23:59 對話紀錄）。
- **發現的問題／更正**：咒語的 M1 範圍含 Android 與 Windows，與 M0 的 D-13 延後衝突，依 D-17 先只做 iOS 與 Mac Agent。
- **下一步**：M0 合併後 `feature/p1-skeleton` 改接 `main`。
- **相關檔案**：`docs/m1-report.md`

### 2026-10-27 21:57｜P0｜〔回填〕舊版 iOS 模擬器 runtime 都下載失敗，iOS 17 卡在磁碟空間（H-09、D-18）
- **做了什麼**：記錄 iOS 15.5 無法下載（54d5378），之後 16.4、17.5 也無法下載（9da091f）；Wei 從 Xcode 下載 iOS 17 時因磁碟空間不足失敗，新增 H-09（b2c0244）。
- **為什麼這樣做**：門檻 #6 要求 iOS 15 相容，實機是 iOS 18.5，只能靠模擬器；三個版本都下載不到，就把最低支援版本的決定留給 Wei（D-18）。
- **試過但放棄**：清空間：刪 Steam、代理 `cargo clean` 刪掉 5.8 GB、Time Machine 本機快照一度佔住空間（HUMAN_TODO H-09「現況」）。下載指令的完整參數〔回填〕未留紀錄，log 只有「not available for download」。
- **發現的問題／更正**：Wei 一度看到「iOS 17 模擬器」，實為手機型號 iPhone 17（iOS 26.2），不是 iOS 版本（依 Wei 貼回的 10-27 21:55 對話紀錄）。
- **下一步**：10-28 Wei 裝好 iOS 17.0 後驗證（見 14:08 條目）。
- **相關檔案**：`logs/ios15-runtime-download.out`、`logs/ios16.4-runtime-download.out`、`logs/ios17.5-runtime-download.out`

### 2026-10-27 20:02｜P0｜〔回填〕延遲判定改用 Mac 單一時鐘（bb0cadf）
- **做了什麼**：analyze.js 延遲改為「Mac 收到手機回報條碼的時刻 − Mac 送出該幀的時刻」，另加手機時鐘漂移指標；兩種數字都留在 analysis 檔。
- **為什麼這樣做**：手機時鐘只在開頭 ping/pong 校正一次，10 分鐘內漂 −42～+18 ms，30 分鐘輪中途還整段跳約 80 ms，校正後的延遲失真（720p30 第一輪 150 ms，Mac 時鐘 129 ms）。Mac 單一時鐘多含一段 WebSocket 上行，是保守上界。
- **試過但放棄**：以手機校正後時鐘算延遲（保留為參考欄位，不作判定）。週期性重新校正是否評估過〔回填〕未留紀錄。
- **發現的問題／更正**：720p30 兩輪延遲 129 ms 與 75 ms 的差異原因未查明（m0-report §2.2）。
- **下一步**：之後所有延遲判定都用 Mac 時鐘欄位。
- **相關檔案**：`scripts/lib/analyze.js`、`docs/m0-report.md` §2.2

### 2026-10-27 19:00｜P0｜〔回填〕iOS 27 強制 UIScene，否則啟動即崩潰（cd6ad14）
- **做了什麼**：iOS 殼改由 SceneDelegate 建立視窗，Info.plist 加 UIApplicationSceneManifest；之後 UIScene 版在實機 60 秒複驗 86 ms、29.9 fps（7804fcb）。
- **為什麼這樣做**：iOS 27 模擬器上未採用 UIScene 的 App 建立場景時中斷（`_UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption`，SIGTRAP）。
- **試過但放棄**：無（〔回填〕未留其他嘗試的紀錄）。
- **發現的問題／更正**：無。
- **下一步**：正式 App（apps/ios）一開始就採用 UIScene。
- **相關檔案**：`spikes/ios-shell/Sources/AppDelegate.swift`、`logs/analysis-ios-str0m-pattern-720p30-20261027-200238.txt`

### 2026-10-27 18:56｜P0｜〔回填〕AU 切分錯誤造成 iPhone 每 6 秒卡 4 秒（977420b）；更正先前「模擬器驗證正常」
- **做了什麼**：Annex-B 切分器依 H.264 §7.4.1.2.3 修正（VCL NAL 之後出現類型 6～9、14～18 就開新 AU），str0m 與 Pion 兩版都修並加回歸測試；之後跑完 66 分鐘 iPhone 套件，更正模擬器結論（783f4b6）。
- **為什麼這樣做**：VideoToolbox 在 IDR 前插的 SEI 與參數集被併進前一個 P 幀，iOS WebKit 的 VideoToolbox 解碼器回 −12348，停到下一個可用關鍵幀。Mac Chrome 容忍這種錯誤，所以本機煙霧測試看不出來。
- **試過但放棄**：〔回填〕未留紀錄。
- **發現的問題／更正**：b722657 的「模擬器 720p 解碼與條碼取樣正常」不成立：重看 log 有同樣卡頓（每 6 秒只解出約 59 幀、反覆 PLI），當時沒檢查 fps。紀錄矛盾：b722657 寫模擬器為「iPhone 17 / iOS 27.1」，m0-report 更正段寫「iOS 26.2」，哪個正確〔回填〕未留紀錄。修正前的 5 次 iPhone 試跑列在帳本歷史紀錄。
- **下一步**：之後模擬器與實機驗證都要看 fps 與 PLI，不只看「有畫面」。
- **相關檔案**：`docs/m0-report.md` §2.2、`spikes/webrtc-str0m/src/h264.rs`、`spikes/webrtc-pion/annexb.go`

### 2026-10-27 16:21｜P0｜〔回填〕ADR 0001 選 str0m（D-14）
- **做了什麼**：ADR 0001 比較 str0m 與 Pion（4e9a690），Wei 核准採用 str0m（ce68947）；修正版 2 小時 RSS 重測通過（c541f39）。
- **為什麼這樣做**：str0m 可與 Rust 桌面程式同行程，不需 sidecar 的程序管理、IPC、額外簽章與公證；常駐記憶體約為 Pion 的 1/6；修正 1 ms 阻塞後延遲與 Pion 相同（38 vs 39.5 ms），CPU 差異可忽略。代價：0.x 版 API 常變（鎖 `=0.6.3`）、sans-IO 事件迴圈時序要自己負責、未開 BWE。
- **試過但放棄**：Pion sidecar：成熟度高、v3 API 穩定，但多一個執行檔要簽章公證並走 IPC。webrtc-rs 依咒語 D-01 不採用，理由〔回填〕未留紀錄。
- **發現的問題／更正**：改選 Pion 的條件寫進 ADR：iPhone 實機量測中 str0m 出現 Pion 沒有的問題（之後未發生）。
- **下一步**：iPhone 實機量測。
- **相關檔案**：`docs/adr/0001-webrtc-stack.md`、`spikes/webrtc-str0m/BUILD-NOTES.md`

### 2026-10-27 13:59｜P0｜〔回填〕str0m 事件迴圈 timeout 到期仍阻塞 1 ms，造成逐封包延遲（084d724）
- **做了什麼**：timeout 已到期時不再讀 UDP 等待，直接 `handle_input(Input::Timeout(now))`；同時加 `--fps`。
- **為什麼這樣做**：煙霧測試 str0m 延遲 69.5 ms、Pion 40.5 ms（0977f48）。未開 BWE 時 str0m 用 NullPacer，每送一個 RTP 封包就要求立即 timeout，舊迴圈仍設至少 1 ms 讀取等待，關鍵幀數十個封包累積成數十 ms。修正後 str0m 38 ms，與 Pion 相同。
- **試過但放棄**：〔回填〕未留紀錄。
- **發現的問題／更正**：這是 sans-IO 的代價：時序要由應用程式負責，寫錯了函式庫不會提醒；已寫進程式註解並把 150 秒延遲比對當回歸測試（ADR 0001 §3.4、§5）。
- **下一步**：修正版重跑 2 小時 RSS。
- **相關檔案**：`spikes/webrtc-str0m/src/main.rs`、`logs/*-str0m-20261027-114110.*`、`logs/*-str0m-20261027-155907.*`

### 2026-10-27 12:07｜P0｜〔回填〕範圍調整：Windows、Android 延後（D-13）；D-08／09／10 核准
- **做了什麼**：依 iPhone 版咒語把 0.2 Windows 擷取、0.4 Android 標記 deferred；D-08（條碼＋2 Hz 取樣）、D-09（原生 WebSocket 信令）、D-10（Apple Development 簽章）標記已核准；agent-rules §7.4 改為代理直接在 Mac 上執行（33bba83）。
- **為什麼這樣做**：D-13 是 Wei 的範圍指示，延後的具體原因〔回填〕未留紀錄（咒語只寫「這是唯一的開發環境，不使用 Windows 機，也不使用 Android 機」）。D-09：App 內網頁要是 secure context 才有 RTCPeerConnection，secure context 不能連明文 `ws://`（mixed content）。D-10：咒語以 T-12「重建後不重跳權限」驗證 D-10，但選 Apple Development 而非 ad-hoc 的具體理由〔回填〕未留紀錄。
- **試過但放棄**：D-09 的替代方案 `wss://` 自簽憑證：產品裡要教使用者信任自簽憑證，在 iOS WKWebView 沒有可行繞法（m0-report §4）。Android 殼程式碼保留在 `spikes/android-shell/`，未建置。
- **發現的問題／更正**：無。
- **下一步**：iOS 殼建置。
- **相關檔案**：`PROJECT_STATE.md` §2、`docs/m0-report.md` §4、§5

### 2026-10-27 11:52｜P0｜〔回填〕改在新 repo `~/code/with_mi` 重新開始，不還原 bundle；桌面 `withmi-p0` 只讀
- **做了什麼**：初始化 repo（4764fbb）；從 `~/Desktop/withmi-p0` 匯入 spikes/、scripts/lib/、agent-rules 作為起點（39bd49c）；首次在 Mac 上建置並跑通 str0m／Pion 端到端（0977f48）；新 repo 的 PROJECT_STATE 與 HUMAN_TODO（e8c0c79）。
- **為什麼這樣做**：Wei 2026-10-27 指示改在新 repo 重新開始，所以咒語步驟 1「還原 bundle」不適用；Wei 為何這樣決定〔回填〕未留紀錄。舊 repo 只讀，其 HUMAN_TODO 已過時（938c19e／788031d）。
- **試過但放棄**：沒匯入舊 repo 的 `.command` 啟動檔、HUMAN_TODO、env-inventory：那些是針對 Linux 沙箱＋computer-use 寫的，本次代理直接在 Mac 上執行（39bd49c）。
- **發現的問題／更正**：首次建置要對齊 str0m 0.6.3 API（修 5 個編譯錯誤，見 BUILD-NOTES）；信令伺服器不支援 WebSocket 分片，Pion 把超過 4 KB 的 SDP offer 切片送出時會斷線，已修；分析器修兩個配對錯誤（D-11）。
- **下一步**：依 iPhone 版咒語調整範圍。
- **相關檔案**：`spikes/webrtc-str0m/BUILD-NOTES.md`、`logs/*-20261027-114110.*`

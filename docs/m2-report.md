# M2 CarPlay 介面＋Widget MVP 驗收報告

> 狀態：**草稿**（2026-10-30 起）。分支 `feature/p2-ui-widgets`（從 `feature/p1-skeleton` 307f68e 開出）。
> 介面依 Wei 的線框「With Mi 線框」（https://claude.ai/artifact/WQN8GHD1tHLZUeFQQYk9jn，7 張 844×390）實作。
> 原則：只採用量測數據，每項附原始 log 路徑。測試結果帳本：`docs/m2-results.md`。

## 1. 驗收門檻

| 指標 | 條件 | 現況 | 判定 |
|---|---|---|---|
| 穩定性 | 7 種 Widget 在 3 台測試機連續運作 8 小時無當機、無記憶體持續成長 | Android 16 模擬器一台（比照 D-22）用最終版跑 7.98 小時：沒有當機，斷線 0 次，log 沒有警告；Agent RSS 暖機後斜率 +0.15 MB/小時，8 小時約多 1 MB（M2-04）。天氣（無 key）與媒體（沒有播放）這次沒有實際資料 | ✅ 單台；3 台未做 |
| Agent 資源 | 閒置 CPU < 2%、RAM < 150 MB | release 版（含 GPU 取樣）：CPU 中位數 0.80%、p95 1.40%、最大 2.00%（438 筆中 1 筆碰到 2%，沒有超過）；RSS 中位數 15.8 MB、最大 51.3 MB（M2-04） | ✅ |
| 畫面效能 | Android 7 機 Dashboard 捲動與切頁 ≥ 50 fps | 遙測已加 `navFps`／`navMinFps`（切頁、滑動期間的 fps）；**沒有 Android 7 機**，模擬器數據只能參考。soak 整體 fps 中位數 60、最低 38.2（5760 筆中 3 筆低於 50，原因未查） | ⏳ 待 Android 7 實機 |
| 介面 | Wei 審查通過 | H-20：Wei 2026-10-30 回覆「通過」（截圖 `docs/screenshots/m2-emu-*.png`，commit 07d719f） | ✅ |
| 發佈 | Android 內測版 AAB 建置完成，可上傳 Play 封閉測試軌道 | AAB 本機建置成功（2.6 MB，內含網頁資源）；CI 也會產出。目前未簽章，要等上傳金鑰才能真的上傳（H-25） | ⚠️ 建置 ✅；簽章待 H-25 |

## 2. 工作項目

| 編號 | 內容 | 狀態 | 驗證 |
|---|---|---|---|
| 2.1 | 設計系統：顏色 token（藍＝可點、灰白＝只讀、琥珀＝警告）、卡片（標題＋1 主值＋最多 2 副值）；模板：數值、清單、媒體、視訊（投射佔位）、時鐘 | ✅ | 瀏覽器 844×390 與線框 7 張逐張比對；模擬器截圖 |
| 2.2 | Dashboard（1 大 2 小，4 個場景左右滑）、格狀頁 4×2、全螢幕詳情、夜間時鐘、事件升級（會議前 10 分鐘行事曆升大卡） | ✅ | 同上；`?demo` 參數可重現各畫面 |
| 2.3 | 電腦端版面設定：每個場景 3 格各選 Widget、資料來源設定；手機端長按也可換（D-25） | ✅ | 設定畫面用瀏覽器＋模擬後端操作過（改場景、地區、ICS、自選股、換圖間隔），存出的資料正確、560 px 寬不破版。11-09 Wei 在真實 App 視窗改「休閒」大卡並存檔，設定檔確實更新（H-26） |
| 2.4 | 天氣：中央氣象署 F-C0032-001＋O-A0003-001，15 分鐘一次，註明資料來源 | ✅ | 自製樣本單元測試；11-09 Wei 填入 key 後，iPhone 上的天氣卡正常（Wei 目視回報） |
| 2.5 | 系統監控：sysinfo（CPU、記憶體、網路、磁碟、溫度），每秒；GPU 每 5 秒（macOS ioreg、Windows PDH＋NVML） | ⚠️ macOS ✅；Windows 未實測 | 模擬器顯示 GPU 1%（`docs/screenshots/m2-emu-gpu.png`）；這台 Mac 的 GPU 溫度取不到，顯示 N/A；Windows 只有編譯檢查，沒有機器可跑 |
| 2.6 | 媒體：macOS 先用 mediaremote-adapter（所有 App，含瀏覽器與封面），不能用時退回 AppleScript（Spotify／音樂）；Windows SMTC（含封面）；toggle／prev／next | ✅ macOS；Windows 未實測 | adapter：模擬器顯示 Safari 正在播放的影片、進度與時間（11-09，截圖含 Wei 的私人內容，沒有存進 repo）；adapter 常駐約 8 MB、CPU 0%。控制：用自製測試音，從手機按 播放／暫停／上一首／下一首都送到播放器（19:10）。暫停後場景原本 5 秒內就切走、播放鍵跟著消失；11-09 改成停止播放後「休閒」保留 10 分鐘，模擬器確認暫停 20 秒後仍可按播放恢復。AppleScript 路徑待 H-22；Windows 只有編譯檢查 |
| 2.7 | 行事曆：ICS（含每日／每週重複、EXDATE）；macOS EventKit（設定開啟才用） | ✅ | ICS：單元測試＋模擬器驗證事件升級。EventKit：沒有權限說明時回錯誤不會當掉（單元測試），11-09 Wei 在 App 勾選並允許行事曆權限；iPhone 配對後 Wei 回報真實行程正常顯示 |
| 2.8 | 台股：MIS，盤中 5 秒、盤後 10 分鐘、失敗退避；開盤前顯示「尚未開盤」 | ✅ | 以 10-30 實際回應做單元測試；交易時段單元測試；模擬器顯示加權指數；瀏覽器 `?demo&premarket` 看字樣 |
| 2.9 | 相簿：資料夾輪播，縮到 1280×720 JPEG | ✅ | 單元測試；模擬器顯示 |
| 2.10 | 介面截圖 | ✅ | `docs/screenshots/m2-emu-*.png` |

協定：新增 `ui`（Agent → 手機，原生層原樣轉給網頁）與 `widget_action`（手機 → Agent），手機 hello caps 帶 `ui` 才送，舊版 App 不受影響，不升協定版本（`packages/protocol/PROTOCOL.md`「畫面資料」）。

## 3. 偏離與待決

- **D-25（Wei 2026-10-30）**：
  - 手機長按卡片可以換 Widget（照規格）。換完送回電腦存檔，並推給所有手機（`widget_action {widget:"layout", action:"set_slot"}`）；事件升級期間不能長按換。模擬器驗證：`docs/screenshots/m2-emu-picker.png`、`m2-emu-picked.png`。
  - Dock 按鈕維持線框的 72 px（規格 ≥ 76 dp）。
- **場景**：線框新增「場景由電腦端自動切換」，規格沒有。Agent 每 5 秒判斷：運算（CPU 持續 > 70% 超過 1 分鐘）→ 休閒（偵測到音樂播放；停止播放後保留 10 分鐘，Wei 11-09 決定）→ 工作（平日 09:00–18:00）→ 相簿。手機左右滑視為手動覆寫 10 分鐘。
- **GPU**（2.5）：規格訂 macmon（IOReport 私有 API，可能隨 macOS 更新失效），改用公開的 IORegistry（`ioreg` 的 Device Utilization %，一次約 10 ms、不用 sudo）。代價是沒有 GPU 功耗。Windows 用 PDH＋NVML，AMD／Intel 溫度 N/A，符合規格。
- **媒體**（2.6，D-27）：
  - macOS 用 mediaremote-adapter v0.7.7（`ungive/mediaremote-adapter`，BSD-3），固定 commit e3ff502。`scripts/p2/build-mediaremote.sh` 下載原始碼並用 clang 編譯（不用 cmake），產出放在 `build/`，不進 repo。
  - 打包：`tauri.macos.conf.json` 把 framework 放進 `Contents/Frameworks/`，Perl 腳本與測試程式放在 framework 的 Resources 裡；release workflow 的 macOS job 先跑建置腳本。開發時用環境變數 `WITHMI_MEDIAREMOTE` 指定 framework。
  - Agent 啟動時跑一次 adapter 的 `test`，通過才常駐 `stream`；找不到、測試沒過或 `stream` 結束，就退回 AppleScript。adapter 依賴 macOS 私有框架，系統更新後可能失效。
  - `stream` 外面包一層 sh 監看 Agent：實測 Agent 被 kill -9 時 perl 會留在背景，加上後 5 秒內會一起結束。
  - AppleScript 退路仍只支援 Spotify 與「音樂」，「音樂」沒有封面。
- **行事曆**（2.7）：EventKit 預設關閉，設定視窗勾選才會跳權限詢問；ICS 的 TZID 一律當本地時間、只支援每日／每週重複。
- **App 權限**：新增 `Info.plist`（行事曆、自動化的用途說明）與 `Entitlements.plist`。沒有這兩個檔，打包版的 App 要不到行事曆權限，自動化也可能被擋。
- **天氣**（2.4）：沒有 API key，回應格式依官方文件撰寫，待 H-21 實測。
- **台股開盤前**原本顯示「0.00 · 0.00%／已收盤」（證交所開盤前把參考價設成昨收，數值沒錯）。11-03 改成：Agent 送 `session`（`pre`／`open`／`closed`），平日 09:00 前顯示「尚未開盤」，開盤前輪詢不會睡過 09:00。國定假日沒有判斷，平日一律當交易日。
- **測試機**：只有 Android 16 模擬器；規格要求 3 台測試機與 Android 7 實機量 fps。
- **發佈**（AAB）：上傳金鑰由 Wei 產生與保管（H-25），程式從環境變數讀取。
- **Windows 全部沒有實測**：GPU、SMTC 只確認編譯與 CI 測試通過，沒有 Windows 機器可實際跑。

## 4. 下一步

1. iOS 開發版簽章每 7 天過期（免費帳號）；要長期使用需付費開發者帳號，待 Wei 決定。
3. H-25 上傳金鑰後產出已簽章 AAB。
4. 缺設備：Android 7 實機 fps、3 台測試機、Windows 實測。

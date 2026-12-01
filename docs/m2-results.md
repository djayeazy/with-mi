# M2 測試結果帳本

> 規則同 `docs/agent-rules.md` §8（M1–M6 比照）。測試編號 M2-xx 不重新編號。狀態：✅ PASS／❌ FAIL／⏳ 進行中／— 未跑／⏸ 延後。

## 重跑規則

PASS 且環境指紋相同不重跑；Agent 或手機端程式改動影響到的項目才重跑，舊數據搬到「歷史紀錄」。

## 測試環境

| 項目 | 值 |
|---|---|
| 電腦 | Mac mini M4／16 GB／macOS 27.0.1 |
| 手機 | Android 16 模擬器（AVD withmi-api36，2400×1080，arm64），Agent 位址 10.0.2.2 |
| Agent | `withmi-agentd`（debug 版截圖；soak 用 release 版） |

## 結果總表

| 編號 | 項目 | 狀態 | 量測值 | 原始 log | 日期／commit |
|---|---|---|---|---|---|
| M2-01 | Rust 單元＋整合測試（ui 快照、widget_action、各資料來源解析） | ✅ | lib 19、handshake 12、tls 3、mdns 1 全過；clippy `-D warnings` 通過 | `cargo test -p withmi-agent-core` | 10-30／8dc31d5 |
| M2-02 | 協定 fixtures 三邊一致（新增 ui、widget_action） | ✅ | Rust 3、Swift 19、Kotlin 19 全過 | `swift test`、`./gradlew :kit:test` | 10-30／f8b6c49 |
| M2-03 | 模擬器端到端：Agent 資料送到畫面（系統監控、台股、相簿、行事曆事件升級） | ✅ | 7 張截圖 | `docs/screenshots/m2-emu-*.png`；`logs/p2-emu-*.jsonl` | 10-30 |
| M2-04 | 8 小時 soak：Agent CPU／RSS、手機 fps／heap、斷線 | ✅（單台模擬器） | 7.98 小時、438 筆取樣。Agent CPU 中位數 0.80%、p95 1.40%、最大 2.00%（只有 1 筆碰到 2%，沒有超過）；RSS 中位數 15.8 MB、最大 51.3 MB，暖機後斜率 +0.15 MB/小時；斷線 0 次；手機 fps 中位數 60.0、最低 38.2（5760 筆，低於 50 的 3 筆，集中在 07:06–07:13，原因未查）；JS heap 斜率 0（Android WebView 這個值不會變，不能當判斷依據）。log 沒有 WARN／ERROR。切頁 fps 只有 1 筆，soak 期間沒有人滑，不列入判定 | `logs/T-M2/soak-20261106-063931.{summary,samples.csv,jsonl,log}` | 11-06 06:39–14:39／2e944fb |
| M2-08 | 手機長按換 Widget → Agent 存檔 → 推回 layout | ✅ | 模擬器：相簿場景小卡 2 天氣 → 台股，settings.json 已更新；整合測試 13/13 | `docs/screenshots/m2-emu-picker.png`、`m2-emu-picked.png` | 10-30 |
| M2-09 | GPU 真實數值（macOS） | ✅ | 模擬器詳情頁顯示 GPU 1%；GPU 溫度 N/A（這台 Mac 沒有對應感測器標籤） | `docs/screenshots/m2-emu-gpu.png` | 11-05 |
| M2-10 | Windows GPU／SMTC | ⚠️ 只有編譯 | 沒有 Windows 機器，`cargo check --target x86_64-pc-windows-msvc` 與 CI | | 11-05 |
| M2-11 | EventKit 無權限說明時不當機 | ✅ | 單元測試。11-09 Wei 在 App 勾選行事曆並允許權限，iPhone 配對後回報行事曆卡顯示真實行程正常（Wei 目視） | `cargo test` | 11-05 |
| M2-12 | 設定畫面 | ✅ | 11-05 瀏覽器＋模擬後端：存出的資料正確。11-09 Wei 操作真實視窗：settings.json 21:36 更新，「休閒」大卡由媒體改系統監控、`eventkit: true` | `~/Library/Application Support/tw.withmi.agent/settings.json` | 11-09 |
| M2-13 | 內測版 AAB 建置 | ✅ 未簽章 | 2.6 MB，內含 `base/assets/web/`；簽章待 H-25 | `apps/android/app/build/outputs/bundle/release/` | 11-05 |
| M2-14 | mediaremote-adapter（macOS 媒體） | ✅ | 自我測試 exit 0；以 App 內目錄結構啟動 Agent，找到 framework 並常駐 stream；模擬器媒體卡顯示 Safari 的影片標題、頻道、進度 17:35／24:34；場景自動切到「休閒」。adapter 約 8 MB、CPU 0%。Agent 被 kill -9 或 SIGINT 後 5 秒內 adapter 一起結束。11-09 19:10 補測控制：在內建瀏覽器播自製測試音，從模擬器按 播放／下一首／上一首／暫停，網頁的 Media Session 依序收到 play、nexttrack、previoustrack、pause。單元測試 2 個 | 截圖含私人內容，沒有存 | 11-09 |
| M2-05 | Android 7 實機切頁 fps ≥ 50 | — | 沒有 Android 7 機 | | |
| M2-06 | 天氣實際 API | ✅（Wei 目視） | 11-09 Wei 在 App 填入中央氣象署 key（桃園市），iPhone XS Max 配對 App 後回報天氣卡正常。代理沒有看到畫面，回應格式沒有另外檢查 | | 11-09 |
| M2-07 | 媒體控制實際操作 | — | 待 H-22 | | |

## 歷史紀錄

- M2-04 第一次 soak（07:18–08:13，0.93 小時，因改 D-25 中斷）：Agent CPU 中位數 0.80%、p95 1.40%；RSS 中位數 13.8 MB、最大 46.0 MB；手機整體 fps 中位數 60；切頁 fps 只有 1 筆（7.1，啟動時，不具代表性）。`logs/T-M2/soak-20261030-071839.summary`
- M2-04 第三次 soak（11-05 22:37–11-06 06:37，2e944fb，**不算數**）：測試照片與 ICS 已被清空，相簿（960 筆警告）與行事曆（404，100 筆）全程走錯誤路徑，台股連線失敗 3 筆。7.98 小時、438 筆；Agent CPU 中位數 0.70%、p95 0.90%、最大 1.10%；RSS 中位數 16.0 MB、最大 20.4 MB，斜率 −0.22 MB/小時；斷線 0 次；fps 中位數 60、最低 57.4。`logs/T-M2/soak-20261105-223754.summary`
- M2-04 第二次 soak（10-30 08:16–16:17，a74c136，尚無 GPU 取樣）：8.00 小時、439 筆；Agent CPU 中位數 1.10%、p95 1.80%、最大 2.60%（超過 2% 有 3 筆）；RSS 中位數 14.8 MB、最大 58.1 MB，斜率 +0.42 MB/小時；斷線 0 次；fps 中位數 60.0、最低 51.4。`logs/T-M2/soak-20261030-081653.summary`

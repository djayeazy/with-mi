# With Mi M0 測試結果（結果帳本）

> 唯一結果帳本。測試編號 T-01～T-23 固定，不得更改或重新編號。
> 每完成一項測試立刻寫入本檔並 commit（`p0(results): T-xx 說明`）。
> 建立：2026-10-28 11:30，**由 log 回填**（步驟 0）。回填來源：`docs/m0-report.md`（2026-10-28 08:20 草稿）、`docs/adr/0001-webrtc-stack.md`、`logs/`。回填項目不重跑。
> 注意：`.gitignore` 排除 `logs/*.log`、`*.csv`、`*.jsonl`、`*.out`，這幾種原始檔預設只在 Mac mini 本機；本帳本引用到的已用 `git add -f` 強制加入（如 `memtest-*.runner.log`、`recv-*.jsonl`），只有標「僅本機」的不在 git。`.txt／.summary` 不受排除。
> 2026-10-28 核對：量測值、log 路徑、commit 已逐項對照 `logs/` 原始檔與 git 紀錄，修正 T-07 判定說明、本段 `.log` 說明，補上 T-06 的 UIScene 複驗與歷史紀錄中 AU 修正前的 5 次試跑。

---

## 1. 重跑規則

| 情況 | 處理 |
|---|---|
| PASS，且環境指紋與目前相同 | **不重跑**，直接引用 |
| PASS，但環境指紋改變 | 只重跑受影響的項目，舊數據搬到「歷史紀錄」 |
| FAIL | 調整後重跑，舊數據搬到「歷史紀錄」 |
| 未跑／進行中 | 照常執行 |
| 帳本沒有、但 `logs/` 或 `m0-report.md` 有數據 | 先回填並標註「由 log 回填」，不重跑 |

**環境指紋**＝手機型號／iOS 版本／macOS 版本／WebRTC 堆疊與版本／編碼參數（解析度、fps、位元率上限、profile）／連線方式（Wi-Fi 頻段或 USB）。
原始 log 一律放 `logs/T-xx/`，檔名含日期，不得刪除或覆寫。本次回填的舊 log 維持原路徑不搬動。

---

## 2. 測試環境

| 項目 | 值 |
|---|---|
| 開發主機 | Mac mini／Apple M4／16 GB／macOS 27.0.1；Xcode 27.1（iOS SDK 27.1） |
| 測試手機 | **主測試機（PD-12）**：測試用 iPhone XS Max（iPhone11,6，A12），DEVICE_ID <裝置 UDID> |
| iOS 版本 | 18.5（實機）；模擬器 iOS 17.0（21A328）、26.2、27.0（僅功能參考） |
| Wi-Fi | AP：ASUS RT-AC86U（雙頻，`arp -a` 主機名 rt-ac86u-db08，192.168.50.1）；手機 IP 192.168.50.235，Mac 有線 192.168.50.108。**頻段：5 GHz**（Wei 2026-10-28 確認） |
| USB 連接埠 | 由 `system_profiler SPUSBHostDataType` 推斷：接在非 Thunderbolt 的「USB 3.1 Bus」（3 個 Thunderbolt 埠皆無裝置）→ **Mac mini 正面 USB-C**，未經 Hub；link 480 Mb/s，供電 12 W（2400 mA）。實體埠待 H-13 確認。量測期間手機以傳輸線接 Mac 並持續充電 |
| WebRTC 堆疊 | str0m 0.6.3（採用，D-14）；Pion webrtc v3.2.24（比較組） |
| 編碼參數（合成測試畫面） | H.264 Baseline、無 B-frame、realtime、GOP 2 秒；720p30 2500k／720p15 1500k／480p30 1000k（`spikes/testsrc/make-pattern.sh`） |
| 簽章 | Apple Development: <Apple ID> (<憑證 ID>)，TeamIdentifier <TEAM_ID>；無 Developer ID |
| repo commit | `spike/p0` @ 9eccfe3（2026-10-28 回填時） |

---

## 3. 結果總表

狀態：✅ PASS／❌ FAIL／⏳ 進行中／— 未跑／⏸ 延後

| 編號 | 測試項目 | Go 條件 | 狀態 | 量測值 | 原始 log 路徑 | 日期 | commit |
|---|---|---|---|---|---|---|---|
| T-01 | 既有單元測試：條碼 | 90/90 | ✅ PASS | 8 項全過；經 H.264 壓縮後 90/90 幀條碼正確，最低對比度 219（門檻 60）；Node v22.22.3 | `logs/T-01/barcode-20261028-122002.txt` | 2026-10-28 | 7730a21 |
| T-02 | 既有單元測試：信令 | 21/21（現為 22 項，含分片重組） | ✅ PASS | 22/22；Node v22.22.3 | `logs/T-02/signaling-20261028-122002.txt` | 2026-10-28 | 7730a21 |
| T-03 | 既有單元測試：延遲分析器 | 9/9（現為 13 項） | ✅ PASS | 13/13；Node v22.22.3 | `logs/T-03/analyze-selftest-20261028-122002.txt` | 2026-10-28 | 7730a21 |
| T-04 | str0m 穩定性（RSS） | RSS 成長 < 10% | ✅ PASS（由 log 回填，依 D-15 以 8 小時判定） | 8 小時：起始 8.4 MB→結束 4.8 MB（−42.7%），峰值 +6.6%，平均 5.5 MB；送出 863,534 幀 | `logs/memtest-str0m-20261027-235932.summary`／`.csv`／`.runner.log` | 2026-10-28 | 9eccfe3 |
| T-05 | Pion 2 小時穩定性 | RSS 成長 < 10% | ✅ PASS（由 log 回填） | 起始 53.8 MB→結束 33.8 MB（−37.2%），峰值 0.0%，平均 43.2 MB；平均 CPU 1.45%（csv `sender_cpu_pct` 平均）。指紋差異：AU 切分修正（977420b）前的版本 | `logs/memtest-pion-20261027-135827.*` | 2026-10-27 | 4e9a690 |
| T-06 | iPhone 720p30 播放 10 分鐘（Wi-Fi） | 平均 ≥ 15 fps，記錄是否達 30 | ✅ PASS（由 log 回填） | 29.7 fps，**達 30 fps**；掉幀 4／17,814；掉包 0；jitter 中位數 2 ms；thermalState nominal。另有 UIScene 版（cd6ad14）60 秒複驗：Mac 時鐘延遲 86 ms、fps 29.9、nominal（僅複驗，不取代本筆） | `logs/analysis-ios-str0m-pattern-720p30-20261027-185651.txt`；複驗 `-200238.txt` | 2026-10-27 | 783f4b6 |
| T-07 | iPhone 720p15 播放 10 分鐘（Wi-Fi） | 記錄 | ✅ PASS（由 log 回填） | 14.98 fps（目標 15）；延遲中位數 115 ms／p95 154 ms；掉幀 0；nominal。註：原始檔寫「FAIL ❌（14.98 fps vs 門檻 15 fps）」，是分析器套用 720p30 的 15 fps 門檻；本項條件為「記錄」，以 PASS 計 | `logs/analysis-ios-str0m-pattern-720p15-20261027-190757.txt` | 2026-10-27 | 783f4b6 |
| T-08 | iPhone 480p30 播放 10 分鐘（Wi-Fi） | 記錄 | ✅ PASS（由 log 回填） | 30.0 fps；延遲中位數 72 ms／p95 129 ms；掉幀 0；nominal | `logs/analysis-ios-str0m-pattern-480p30-20261027-191904.txt` | 2026-10-27 | 783f4b6 |
| T-09 | 區網端到端延遲 | 中位數 ≤ 150 ms | ✅ PASS（由 log 回填） | 720p30 Mac 單一時鐘：129 ms（p95 181）／10 分鐘輪；75 ms（p95 99）／30 分鐘輪。保守值（含 WebSocket 上行） | `logs/analysis-ios-str0m-pattern-720p30-20261027-185651.txt`、`-193010.txt` | 2026-10-27 | 7804fcb（判定法 bb0cadf） |
| T-10 | 30 分鐘連續播放 720p30 | 不中斷、thermalState 未達 .serious | ✅ PASS（由 log 回填） | 1800 秒全程 nominal；30.0 fps（全程 29.9）；掉幀 0／53,963；掉包 0；無斷線 | `logs/analysis-ios-str0m-pattern-720p30-20261027-193010.txt` | 2026-10-27 | 7804fcb |
| T-11 | 最低支援版本相容（D-18：iOS 17，原門檻 iOS 15） | 可建立 RTCPeerConnection 並播放 | ✅ PASS（依 D-18：最低支援 iOS 17） | **iOS 17.0 模擬器**（iPhone 15 Pro，runtime 21A328）：`isSecureContext=true`、有 RTCPeerConnection、`file://` 載入、信令走 D-09 原生橋接；720p30 播放 120 秒，29.0 fps、解碼 3,535 幀、codec video/H264 1280×720、掉包 0、條碼成功率 98.4%、Mac 時鐘延遲 54 ms（模擬器數據只作功能參考）；PLI 11 次（實機為 0）。App MinimumOSVersion 15.0。iOS 15.5／16.4 模擬器 runtime 在 Xcode 27.1 仍無法下載，手邊也沒有 iOS 15～17 實機。已驗證：iOS 17.0 模擬器、18.5 實機、26.2／27.0 模擬器。iOS 17 僅模擬器驗證；實機最低驗證到 iOS 18.5（XS Max）。 | `logs/T-11/analysis-ios-sim-str0m-pattern-720p30-20261028-135921.txt`、`signal-ios-sim-str0m-pattern-720p30-20261028-135921.log`；下載失敗 `logs/ios15-runtime-download.out` 等 | 2026-10-28 | 7d26780 |
| T-12 | macOS 擷取：Picker 與權限 | 無 bypass 警示；重建後不重跳權限 | ✅ PASS | Wei 人眼判定（2026-10-28 21:36）：三輪選取後都**沒有出現警告視窗或權限請求**，錄影時選單列有紫色錄影圖示（正常指示）。全程 `CGPreflightScreenCaptureAccess()=false`：走 Picker 選取的視窗不需要螢幕錄製授權，所以也沒有可重跳的權限；**重建後**（run4、run5，Apple Development 簽章）照樣直接擷取、無任何提示 → D-10 條件成立。前兩輪 Picker 沒出現，見歷史紀錄 | `logs/T-12/mac-capture-run3-*.log`、`run4-rebuilt-*.log`、`run5-*.log` | 2026-10-28 | 49b2646 |
| T-13 | VideoToolbox 硬體編碼 | 啟用；每幀耗時中位數／p95 | ✅ PASS | `UsingHardwareAcceleratedVideoEncoder=1`（三輪都是）。**run5（Safari 播 YouTube，961×978 視窗 → 1280×720 baseline）**：每幀編碼耗時中位數 **9.41 ms**、p95 **14.53 ms**；擷取 28.57 fps、879 幀、位元率 2.12 Mbps（目標 2.5 Mbps）、關鍵幀 15。最大值 1067 ms 只出現一次，推測是串流開頭暖機，未驗證。對照：run4（重建後，960×876，內容未知）20.5 fps、中位數 5.97／p95 17.07 ms；run3（選到程式自己的小視窗）22.4 fps、5.34／7.49 ms。`MaxFrameDelayCount=0` 回傳 -12900（此編碼器不支援，其餘參數皆 status=0） | `logs/T-12/mac-capture-run5-20261028-213554.log`（另 run3、run4） | 2026-10-28 | 49b2646 |
| T-14 | 完整鏈：Mac 視窗 → iPhone 10 分鐘 720p | 同 T-06、T-09 | ✅ PASS | **條碼視窗輪**（10 分鐘、Wi-Fi 5 GHz）：Mac 畫面更新 → iPhone 顯示延遲中位數 **119 ms**（p95 146，含擷取與編碼，Mac 單一時鐘）；fps **27.5**；掉幀 0、掉包 0；jitter 中位數 1 ms；全程 nominal；條碼讀取成功率 95%。**Safari YouTube 輪**（10 分鐘）：iPhone 25.9 fps（App 回報 29.3）、送端 26.4 fps、約 2.2 Mbps、掉幀 0、nominal（fps 不到 30 是因為 SCK 只在畫面變化時出幀，影片本身多為 24～30 fps） | `logs/T-14/round1/`、`logs/T-14/round2/`；放棄的輪次 `logs/T-14/aborted/` | 2026-10-29 | aa90e87 |
| T-15 | 簽章驗證（Apple Development） | codesign／spctl 結果 | ✅ PASS（由 log 回填） | codesign：valid on disk、satisfies DR、hardened runtime；spctl：rejected（Apple Development 預期結果） | `logs/50-sign-verify.log`（僅本機） | 2026-10-27 | — |
| T-16 | 公證 | 預期 exit 10（缺 Developer ID） | ✅ PASS（符合預期，由 log 回填） | `ci/notarize.sh` exit 10，`WITHMI_P0_NOTARIZE_BLOCKED`；**待 Developer ID 重測** | `logs/50-notarize.log`（僅本機） | 2026-10-27 | — |
| T-17 | 手機硬體解碼確認 | H.264、硬體解碼 | ✅ PASS（旁證） | codec `video/H264`（profile-level-id 42e01f，Constrained Baseline），303／303 筆；WebKit `decoderImplementation`、`powerEfficientDecoder` 仍為 null（WebKit 未提供）。**旁證**：xctrace 錄播放中 120 秒，`videocodecd`（系統 VideoToolbox 編解碼服務）CPU 中位數 14.6%，閒置時 0.0%；WebKit.GPU 16.6%、WebContent 12.5%、App 2.3%（xctrace `% CPU`）。同輪播放 29.6 fps、Mac 時鐘延遲 86 ms、掉幀 0、nominal | `logs/T-17/recv-ios-str0m-pattern-720p30-20261028-122819.jsonl`、`logs/T-17/cpu-summary-20261028-122819.txt`、`logs/T-17/activity-20261028-122819.trace`；閒置對照 `cpu-summary-idle-20261028-122710.txt` | 2026-10-28 | 0c1a486 |
| T-18 | 靜止畫面位元率與送幀 | 靜止時不持續送 30 fps | ✅ PASS | 擷取靜止視窗 5 分鐘：只有選取後前 4 秒送了 118 幀，之後約 5 分鐘 **0 幀**；全程平均 0.37 fps、約 1.2 kbps；iPhone 停在最後一幀、掉幀 0、nominal。發現：靜止期間完全不送幀，也不送關鍵幀，若手機此時重連會沒有畫面可解，產品化（M3）要補定期關鍵幀或回應 PLI | `logs/T-18/` | 2026-10-29 | aa90e87 |
| T-19 | USB 隧道吞吐量（usbmuxd） | 下行 ≥ 50 Mbps 持續 30 秒 | ✅ PASS | 下行（Mac → iPhone）30 秒平均 **299.4 Mbps**、最低 273.3 Mbps；上行 322.1 Mbps、最低 320.5 Mbps（排除第 1 秒）。iproxy（libimobiledevice 1.4.0）轉埠到 App 內 NWListener；USB link 480 Mb/s | `logs/T-19/speedtest-D-20261028-123602.txt`、`speedtest-U-20261028-123602.txt`、`usb-host-20261028.txt` | 2026-10-28 | b92f9eb |
| T-20 | WebRTC 走 USB 可行性 | 可播放，或記錄不可行原因 | ✅ PASS（可行） | **ICE-TCP 經 usbmuxd 可播放**：60 秒 720p30，28.4 fps、Mac 時鐘延遲 88 ms（p95 104）、解碼 1762 幀；ICE 只給 TCP candidate，媒體只能走 USB。做法：str0m 在 Mac 的 127.0.0.1:47910 當 ICE-TCP 被動端（自做 RFC 4571 分幀）；App（Debug）內中繼接住 WebKit 的 TCP 連線，經 Mac 事先以 iproxy 建好的 usbmuxd 上行轉給 str0m。**限制**：(1) WebKit 會丟掉 127.0.0.1 的遠端 candidate（第一輪 ICE 停在 checking、WebKit 從未連入），candidate 必須宣告手機自己的 Wi-Fi IP（192.168.50.235）；(2) 因此手機仍需有一個網路介面的 IP，Wi-Fi 關閉時是否可行未驗證（17:43 已驗證可行，見下方附註）；(3) WebKit 本身沒有產生任何 TCP candidate，只做主動連線；(4) 信令仍走 Wi-Fi。**附註（2026-10-28 16:35，H-14 準備，Wi-Fi 仍開著）**：改用 `scripts/44-ios-usb-session.sh`，信令也經 App 內中繼走 USB，candidate 改宣告手機 USB 介面 `en2` 的 `169.254.182.221`，60 秒 720p30 28.4 fps、Mac 時鐘延遲 83 ms（p95 99）、解碼 1762 幀 → 限制 (1)(4) 已可避開，媒體與信令都不經 Wi-Fi 位址；**附註（2026-10-28 17:43，H-14）：Wi-Fi 關閉可運作**：Wei 從控制中心關閉 iPhone Wi-Fi（未開飛航模式），手機介面清單已無 `en0` 位址，`en2` 的 `169.254.182.221` 仍在；腳本自動宣告該位址，60 秒 720p30 28.4 fps、Mac 時鐘延遲 83.5 ms（p95 98）、解碼 1763 幀、掉幀 0、掉包 0、全程 nominal，信令與媒體都只走 USB → 限制 (2) 解除（`logs/T-20/h14/`）。另試 `utun4` 的 IPv6 ULA `fd0b:6c16:2c2e::1`：WebKit 從未連入，不可用（`logs/T-20/h14-prep/`） | `logs/T-20/session-20261028-124443.txt`、`bridge-20261028-124443.txt`、`sender-ios-str0m-usb-pattern-720p30-20261028-124445.log`；失敗輪 `*-124211.*`／`*-124213.*` | 2026-10-28 | ffc8f0b |
| T-21 | USB 投射 30 分鐘（若 T-20 可行） | 同 T-06、T-09 | ✅ PASS | 1800 秒 720p30 走 USB（ICE-TCP）：fps 29.9（全程 29.9）、解碼 53,930 幀、掉幀 0、掉包 0；Mac 時鐘延遲中位數 **103 ms**／p95 121；jitter 中位數 3 ms；全程 nominal；整段同一條 TCP 連線未中斷（Mac→手機 24.1 MB）。**與 Wi-Fi 對照**：T-10（30 分鐘 Wi-Fi）75／99 ms、30.0 fps；T-06／T-09（10 分鐘 Wi-Fi）129／181 ms、29.7 fps。USB 比 30 分鐘 Wi-Fi 輪多約 28 ms（TCP＋兩段中繼），仍在 150 ms 門檻內 | `logs/T-21/analysis-ios-str0m-usb-pattern-720p30-20261028-124650.txt`、`session-20261028-124648.txt`、`bridge-20261028-124648.txt` | 2026-10-28 | ffc8f0b |
| T-22 | USB 供電：投射 30 分鐘電量變化 | 30 分鐘內電量不下降 | ✅ PASS | **改量整機功耗**（Wei 指示從 100% 直接測，比較投射前後）：每 5 秒經 USB 讀 AppleSmartBattery `PowerTelemetryData`。App 前景不投射 SystemLoad 中位數 **538 mW**（後段 535 mW）→ USB 投射 720p30 30 分鐘 **725 mW**，投射多耗約 **190 mW**。投射期間 USB 輸入 1346 mW、電池仍在充電（BatteryPower +606 mW、`IsCharging` 361/361），原始電量 97→99%（介面 100%），溫度 27.7→28.4 °C、thermalState 全程 nominal；同輪播放 29.9 fps、Mac 時鐘延遲 84 ms、掉幀 0。**限制**：(1) 未照原條件從 ≤ 80% 起跑，接近滿電時充電電流會被調降，USB 輸入 1.3～1.5 W 只是下限；(2) 亮度 50% 手動；(3) 電池健康 76%（2393／3156 mAh、1391 次循環）；(4) 這輪 candidate 宣告 Wi-Fi IP（Wi-Fi 開著），媒體與信令仍經 USB 中繼 | `logs/T-22/power-20261028-223704.csv`、`.summary.txt`、`analysis-ios-str0m-usb-pattern-720p30-20261028-224213.txt` | 2026-10-28 | 72a8e5d |
| T-23 | Wi-Fi 頻段對照 | 記錄 2.4／5 GHz 下的 fps、延遲、抖動 | ⏳ 只有 5 GHz | Wei 確認（2026-10-28）手機連 **5 GHz**，既有 Wi-Fi 結果（T-06～T-10）都算 5 GHz：29.7 fps、129／75 ms。2.4 GHz 尚未測（需 Wei 把手機切到 2.4 GHz 跑 10 分鐘） | 同 T-06～T-10 | 2026-10-28 | — |
| T-W | Windows 擷取 | — | ⏸ 延後 | D-13 | — | — | — |
| T-A | Android 接收端 | — | ⏸ 延後 | D-13；程式碼保留在 `spikes/android-shell/` | — | — | — |

---

## 4. Go/No-Go 摘要

**待定**（2026-10-28 11:30）。

| 門檻 | 對應 | 狀態 |
|---|---|---|
| iPhone 播放 720p | T-06 | ✅ 29.7 fps |
| 區網端到端延遲 | T-09 | ✅ 129／75 ms |
| 30 分鐘連續播放 | T-10 | ✅ 全程 nominal |
| macOS 擷取 | T-12 | ✅ 無 bypass 警示、重建後無提示 |
| str0m 穩定性 | T-04 | ✅（D-15，8 小時） |
| iOS 17 相容（D-18） | T-11 | ✅ iOS 17.0 模擬器通過 |
| 硬體解碼 | T-17 | ✅ H.264，videocodecd 旁證 |
| 靜止畫面省電 | T-18 | ✅ 靜止時 0 fps |
| USB 頻寬 | T-19 | ✅ 下行 299 Mbps |
| USB 供電 | T-22 | ✅ 投射時仍在充電（多耗約 190 mW） |

T-20、T-21、T-23 為資訊收集，不影響 Go/No-Go。

---

## 5. 歷史紀錄

| 日期 | 編號 | 舊狀態 | 舊量測值 | 被取代原因 |
|---|---|---|---|---|
| 2026-10-27 | T-04 | ✅ PASS | str0m 修正前 2 小時：結束 −39.3%、峰值 +1.2%（`logs/memtest-str0m-20261027-115815.*`） | 之後修正 timeout 阻塞（084d724），程式碼改變 |
| 2026-10-27 | T-04 | ✅ PASS | str0m timeout 修正版 2 小時：結束 −32.5%、峰值 +23.2%（`logs/memtest-str0m-20261027-160546.*`，c541f39） | 之後加入 AU 切分修正（977420b），程式碼改變 |
| 2026-10-27 | T-04 | ❌ FAIL | str0m AU 修正版 2 小時：結束 +20.7%（起始值落在波谷），峰值 +73.3%（`logs/memtest-str0m-20261027-215247.*`，3da6c8f） | 依 D-15 改以 8 小時長測判定（235932 通過） |
| 2026-10-27 | T-06 | ❌ FAIL | str0m 720p30 試跑 63 秒：分析器 fps 8.9（`logs/analysis-ios-str0m-pattern-720p30-20261027-183744.txt`） | AU 切分錯誤造成每 6 秒卡 4 秒，修正後（977420b）重跑 |
| 2026-10-27 | T-06 | ❌ FAIL | str0m 720p30 試跑 87 秒：分析器 fps 2.4（`-184144.txt`） | 同上 |
| 2026-10-27 | T-08 | ❌ FAIL | str0m 480p30 試跑 57 秒：分析器 fps 4.7（`logs/analysis-ios-str0m-pattern-480p30-20261027-184238.txt`） | 同上 |
| 2026-10-27 | T-06 | ✅ PASS（短測） | str0m 720p30 63 秒：分析器 fps 28.4、Mac 時鐘延遲 83／102 ms（`-185405.txt`） | 短測，由 10 分鐘正式輪（185651）取代 |
| 2026-10-27 | — | ❌ FAIL | Pion 720p30 iPhone 試跑 108 秒：分析器 fps 5.2（fpsReported 29.7）、延遲中位數 77.5 ms（`logs/analysis-ios-pion-pattern-720p30-20261027-183934.txt`） | AU 修正前；Pion 為比較組，D-14 採用 str0m 後未重跑 |
| 2026-10-27 | T-17 | ⏳ 部分 | codec 只有傳送端為 H.264；decoderImplementation／powerEfficientDecoder 全 null（1801／1801）；未記 mimeType、未量手機 CPU（`logs/recv-ios-str0m-pattern-720p30-20261027-193010.jsonl`） | 遙測補 codec mimeType（0c1a486）並以 xctrace 量手機 CPU 後重跑 |
| 2026-10-28 | T-17 | — 錄製中斷 | 第一輪 5 分鐘播放正常（29.7 fps、84 ms），但 xctrace 只錄到 0.43 秒（end-reason：Device disconnected）（`logs/T-17/*-20261028-122136.*`） | 單獨重試正常，第二輪（122819）錄滿 120 秒 |
| 2026-10-28 | T-11 | —（未跑） | iOS 15／16.4／17.5 runtime 無法下載 | 依 D-18 門檻由 iOS 15 改為 iOS 17 |
| 2026-10-28 | T-11 | — 作廢 | iOS 17.0 模擬器第一輪（`logs/T-11/invalid-port-conflict/`）：實機 iPhone 上仍開著的 App 自動重連同一信令埠 8090，與模擬器輪流互相取代 receiver，數據混雜 | 改用信令埠 8091 重跑（135921），只有 iOS 17.0 連入 |
| 2026-10-28 | T-11 | ⏳ 部分 | iOS 17.0 模擬器通過，iOS 15／16 無法驗證 | D-18（Wei，2026-10-28）最低支援定為 iOS 17，Go 條件改以 iOS 17 判定；deployment target 改為 17.0 |
| 2026-10-28 | T-12 | — 作廢 | run1（21:16）、run2（21:24）：Picker 沒有出現，各等 330 秒逾時（`logs/T-12/mac-capture-run1-*.log`、`run2-*.log`）。App 是 `.accessory`（LSUIElement），自動呼叫 `present()` 時不在前景；run2 加 `NSApp.activate(ignoringOtherApps:)` 仍被系統擋下（前景仍是 Claude） | 改為一般 App 開小視窗，由 Wei 按鈕叫出 Picker（49b2646），run3 起正常 |
| 2026-10-28 | T-22 | ⏳ 既有數據不足以判定 | T-10 期間電量 100%→100%、`batteryCharging=true`，但起始已滿電、亮度未固定、USB 埠未記錄（`logs/recv-ios-str0m-pattern-720p30-20261027-193010.jsonl`，7804fcb） | 改為直接量整機功耗，比較投射前後（Wei 指示從 100% 起測） |
| 2026-10-29 | T-14 | ⏳ 管線已接好 | 模擬器自測 57 ms、27.9 fps（不計入判定，`logs/T-14/selftest/`） | H-17 實機完成 |
| 2026-10-29 | T-18 | — 等 H-17 | 無 | H-17 實測完成 |

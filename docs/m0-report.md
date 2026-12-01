# M0 技術驗證報告（iPhone 版）

> 狀態：**正式版**（2026-10-29 23:50 定稿；Wei 判定 **Go**。沿革：2026-10-28 08:20；21:40 補 macOS 擷取 0.1；10-29 22:45 補完整鏈 T-14、靜止畫面 T-18）。六項門檻量測完成；只剩 T-23 的 2.4 GHz 對照（不影響判定）。
> 原則：只採用量測數據，每項附原始 log 路徑。未量測的項目寫「待量測」，不做推論。

## 1. 結論（Go / No-Go）

**六項門檻全數通過**（2026-10-28 21:40）；#5 依 D-15 以 8 小時長測判定（見 ADR 0001 §3.1）；#6 依 D-18 最低支援改為 iOS 17，iOS 17.0 模擬器通過；#4 由 Wei 人眼判定。**Wei 2026-10-29 判定 Go**，PR #1 合併進 main。完整鏈 T-14（Mac 視窗 → iPhone）也通過：Mac 畫面更新 → iPhone 顯示延遲中位數 119 ms、27.5 fps；靜止畫面 T-18 靜止時 0 fps。
iPhone 端（#1～#3）全部通過且餘裕大：720p 穩定 30 fps、延遲中位數 75～129 ms、30 分鐘全程 `nominal`。

| # | 指標 | Go 條件 | 結果 | 判定 | 原始 log |
|---|---|---|---|---|---|
| 1 | iPhone 播放 720p | 10 分鐘平均 ≥ 15 fps（另記是否達 30 fps） | 720p30：29.7 fps（10 分鐘）、30.0 fps（30 分鐘輪前 10 分鐘），**達 30 fps** | ✅ | `logs/analysis-ios-str0m-pattern-720p30-20261027-185651.txt`、`-193010.txt` |
| 2 | 區網端到端延遲 | 中位數 ≤ 150 ms | 720p30：129 ms（10 分鐘輪）、75 ms（30 分鐘輪）；Mac 單一時鐘、含 WebSocket 上行的保守值 | ✅ | 同上 |
| 3 | 30 分鐘連續播放 | 不中斷、`thermalState` 不到 `.serious` | 1800 秒全程 `nominal`，0 掉幀、0 掉包，無斷線 | ✅ | `logs/analysis-ios-str0m-pattern-720p30-20261027-193010.txt` |
| 4 | macOS 擷取 | Picker 選取後無 bypass 警示；重建後不重跳權限 | Wei 人眼判定：選取後無警告視窗、無權限請求，選單列紫色錄影圖示正常；重建後照樣直接擷取。硬體編碼啟用，720p 每幀 9.4／14.5 ms（中位數／p95），28.6 fps | ✅ | `logs/T-12/mac-capture-run5-20261028-213554.log` 等 |
| 5 | str0m 穩定性 | 2 小時 RSS 成長 < 10% | **8 小時長測（最終版，D-15）**：結束 vs 起始 −42.7%；每小時平均 4.9～5.9 MB，第 8 小時（5.1 MB）低於第 2 小時（5.6 MB）；全程線性斜率 −14 KB/小時；送出 863,534 幀（預期 864,000）。同版 2 小時：依單點定義 +20.7%（起始值落在波谷），30 分鐘窗平均 4.6／5.4／5.4／5.4 MB | ✅（依 D-15） | `logs/memtest-str0m-20261027-235932.*`；2 小時：`-215247.*`、`-160546.*`、`-115815.*` |
| 6 | iOS 15 相容（D-18 改為 **iOS 17**） | 實機或模擬器可建立 RTCPeerConnection 並播放 | **iOS 17.0 模擬器通過**：secure context、RTCPeerConnection、D-09 橋接正常，720p30 播放 120 秒 29.0 fps（模擬器只作功能參考）。iOS 15.5／16.4 runtime 在 Xcode 27.1 無法下載，依 D-18（Wei，2026-10-28）最低支援定為 iOS 17，deployment target 改為 17.0。已驗證：iOS 17.0 模擬器、18.5 實機、26.2／27.0 模擬器 | ✅（依 D-18） | `logs/T-11/analysis-ios-sim-str0m-pattern-720p30-20261028-135921.txt`；下載失敗 `logs/ios15-runtime-download.out` 等 |

## 2. 各項數據

### 2.1 WebRTC 傳送端（0.3）

詳見 `docs/adr/0001-webrtc-stack.md`（已核准，採用 str0m，D-14）。

| 堆疊 | 2 小時 RSS 最大 vs 起始 | 平均 RSS | 平均 CPU | 延遲中位數／p95（Mac 本機 Chrome） |
|---|---|---|---|---|
| str0m（修正後） | 結束 −32.5%／峰值 +23.2% | 7.6 MB | 1.95% | 38 ms／42.1 ms |
| Pion | 結束 −37.2%／峰值 0.0% | 43.2 MB | 1.45% | 39.5 ms／42.5 ms |

### 2.2 iPhone 播放（0.4）

裝置：iPhone XS Max（iPhone11,6，A12），iOS 18.5，Wi-Fi 區網，傳輸線接 Mac（量測期間持續充電）。
傳送端：str0m（含 977420b 的 AU 切分修正），測試圖樣，Mac 與手機同一區網。
套件：`scripts/42-ios-suite.sh str0m`，2026-10-27 18:56–20:00，每輪間隔 60 秒冷卻。總表：`logs/42-ios-suite-str0m.out`。

| 輪次 | 時長 | 平均 fps（10 分鐘） | 達 30 fps | 延遲中位數 | p95 | 掉幀 | 掉包 | jitter 中位數／p95 | JS heap | 電量 | thermalState 最高 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 720p30 | 10 分鐘 | 29.7 | 是 | 129 ms | 181 ms | 4／17814 | 0 | 2／4 ms | 無 API | 100%→100% | nominal |
| 720p15 | 10 分鐘 | 14.98（目標 15） | — | 115 ms | 154 ms | 0 | 0 | 2／3 ms | 無 API | 100%→100% | nominal |
| 480p30 | 10 分鐘 | 30.0 | 是 | 72 ms | 129 ms | 0 | 0 | 2／20 ms | 無 API | 100%→100% | nominal |
| 720p30 發熱 | 30 分鐘 | 30.0（全程 29.9） | 是 | 75 ms | 99 ms | 0／53963 | 0 | 2／3 ms | 無 API | 100%→100% | nominal（1800 秒） |

原始 log（`<runid>` 見各列）：`logs/analysis-<runid>.txt`、`logs/send-<runid>.csv`、`logs/recv-<runid>.jsonl`、`logs/sender-<runid>.log`、`logs/signal-<runid>.log`。
runid 依序為 `ios-str0m-pattern-720p30-20261027-185651`、`ios-str0m-pattern-720p15-20261027-190757`、`ios-str0m-pattern-480p30-20261027-191904`、`ios-str0m-pattern-720p30-20261027-193010`。

說明：

- **延遲採 Mac 單一時鐘**：延遲 = Mac 收到手機回報條碼的時刻 − Mac 送出該幀的時刻，多含一段 WebSocket 上行（數 ms），是保守上界。
  手機時鐘只在開頭 ping/pong 校正一次，之後會漂移（10 分鐘內 −42～+18 ms；30 分鐘輪中途還整段跳約 80 ms），用校正後時鐘算出的數字失真（720p30 第一輪 150 ms，Mac 時鐘 129 ms）。兩種數字都記在 analysis 檔裡（commit bb0cadf）。
- **720p30 兩輪延遲差異**：第一輪 129 ms，30 分鐘輪 75 ms，條件相同。第一輪的延遲在 10 分鐘內由約 100 ms 升到約 145 ms，原因未查明（Wi-Fi 狀況或 WebKit jitter buffer 都有可能）；兩輪都在門檻內。
- **720p15 的 14.98 fps** 是傳送端目標 15 fps 的四捨五入誤差，不是門檻失敗；M0 門檻 #1 針對 720p30。
- **電量** 全程 100%：手機接線充電，耗電數據不可用。電池溫度 iOS 不開放，以 `thermalState` 代替。
- **JS heap**：iOS WKWebView 沒有 `performance.memory`，無法量測。
- **解碼器**：WebKit 不回報 `decoderImplementation`。
- **UIScene 版本**：套件跑完後重裝採用 UIScene 的版本（cd6ad14），60 秒複驗：延遲 86 ms、fps 29.9、`nominal`（`logs/analysis-ios-str0m-pattern-720p30-20261027-200238.txt`）。

**更正：先前的模擬器功能驗證結論有誤。** 先前寫的「iPhone 17 模擬器（iOS 26.2）720p 解碼播放正常」不成立：重看那次 log 有同樣的卡頓（每 6 秒只解出約 59 幀、反覆 PLI、WebKit 解碼錯誤 −12348），只是當時沒有檢查 fps。
根因是兩個傳送端的 Annex-B 存取單元（AU）切分錯誤：IDR 之前的 SPS／PPS／SEI 被黏到上一個 P 幀的尾巴。依 H.264 §7.4.1.2.3，VCL NAL 之後出現 NAL 類型 6～9、14～18 就要開始新的 AU。
str0m 與 Pion 都已修正並加單元測試（977420b）。修正後模擬器與實機都穩定 30 fps、PLI 0。

**iOS 27 相容性**：iOS 27 模擬器上啟動即崩潰（`_UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption`，SIGTRAP），原因是 iOS 27 強制採用 UIScene 生命週期。已改用 `SceneDelegate`（cd6ad14）。iOS 27.0 模擬器 30 fps、PLI 0；iOS 26.2 模擬器正常啟動。

### 2.3 macOS 擷取（0.1）

以 Apple Development 憑證簽章（`spikes/mac-capture/build/mac-capture.app`）。2026-10-28 H-05 量測，數據與 log 見帳本 T-12、T-13：

| 項目 | 結果 |
|---|---|
| 硬體編碼啟用 | ✅ `UsingHardwareAcceleratedVideoEncoder=1` |
| 每幀編碼耗時中位數／p95 | 9.41／14.53 ms（Safari 播 YouTube → 720p baseline） |
| 實際 fps／位元率 | 28.57 fps／2.12 Mbps（目標 2.5 Mbps） |
| Picker 是否出現 bypass 警示（人眼判定） | 無（Wei）；選單列紫色錄影圖示正常 |
| 重建後權限是否重跳（D-10） | 不重跳：走 Picker 不需螢幕錄製授權，重建後照樣直接擷取 |
| 完整鏈 Mac 擷取 → str0m → iPhone 10 分鐘 720p（T-14） | ✅ 條碼視窗：延遲中位數 119 ms（p95 146，含擷取與編碼）、27.5 fps、掉幀 0；Safari YouTube：25.9 fps、約 2.2 Mbps、掉幀 0（`logs/T-14/`） |
| 靜止畫面（T-18） | ✅ 靜止約 5 分鐘送 0 幀（平均 0.37 fps、1.2 kbps）；靜止時也不送關鍵幀，M3 要補定期關鍵幀或回應 PLI（`logs/T-18/`） |

注意：`.accessory` App 自動呼叫 Picker 時 Picker 不會出現（App 不在前景，也不能自己搶前景）。正式版要由使用者在 App 視窗或選單操作後才叫出 Picker。

### 2.4 簽章與公證（0.5）

| 項目 | 結果 | log |
|---|---|---|
| `codesign -dv --verbose=4` | `Authority=Apple Development: <Apple ID> (<憑證 ID>)`、`TeamIdentifier=<TEAM_ID>`、hardened runtime 已啟用 | `logs/50-sign-verify.log` |
| `codesign --verify` | valid on disk、satisfies its Designated Requirement | 同上 |
| `spctl -a -vv` | rejected（預期：Apple Development 憑證不能用於對外發佈） | 同上 |
| 公證 `ci/notarize.sh` | exit 10（缺 Developer ID），**待 Developer ID 重測** | `logs/50-notarize.log` |

## 3. 備案數據

未達標時才填。

- 720p 未達 15 fps → 480p 數據見 2.2；MJPEG／WebCodecs over WebSocket 備援：待評估。

## 4. D-09 對 P3 工作量的影響

D-09：信令改走原生 WebSocket，網頁不直接開 `ws://`。原因是 App 內網頁要成為 secure context 才有 `RTCPeerConnection`，而 secure context 不能連明文 `ws://`（mixed content）。

- **媒體面不受影響**：RTP／DTLS／SRTP 走 `RTCPeerConnection` 自己的 UDP，不受 mixed content 限制。
- **新增工作量（以本 spike 實際程式碼估計）**：
  - iOS：`SignalBridge.swift` 120 行（WebSocket client、重連、雙向佇列、`WKScriptMessageHandler`），約 0.5 人日。
  - Android：同等功能（`addJavascriptInterface`），約 0.5 人日（程式碼在 `spikes/android-shell/`，未建置驗證）。
  - 共用網頁：`bridge.js` 168 行，原生與桌機 `WebSocket` 兩種模式共用，已完成。
  - 產品化時另需：背景／前景切換時的重連、錯誤回報、多台電腦的連線選擇，估各平台 +0.5～1 人日。
- **換掉的風險**：在產品中教使用者信任自簽 TLS 憑證（`wss://`）。這在 iOS WKWebView 沒有可行的繞法。
- **合計**：P3 約 +2～3 人日（兩個平台）。
- 實機驗證：iPhone XS Max（iOS 18.5）以 D-09 橋接完成 66 分鐘量測，`isSecureContext=true`、`RTCPeerConnection` 可用，原生 `ws://` 不受 mixed content 影響。
- 實作注意：斷線期間的遙測不可排隊，否則重連後會一次灌進上一頁的過期資料（已在 `SignalBridge.swift` 處理）。

## 5. 延後項目的剩餘驗證清單

| 項目 | 原因 | 要驗證的事 |
|---|---|---|
| 0.2 Windows 擷取（WGC） | 範圍調整（D-13） | WGC 擷取＋硬體編碼的 fps 與編碼耗時；與 str0m 傳送端串接 |
| 0.4 Android 量測 | 範圍調整（D-13） | `spikes/android-shell/` 建置；WebViewAssetLoader 的 secure context；D-09 橋接；720p fps／延遲／發熱 |
| 0.5 公證 | 無 Developer ID | 取得 Developer ID 後重跑 `ci/notarize.sh`，確認公證與 stapling |
| iOS 17 實機 | iOS 17 只在模擬器驗證（實機為 18.5） | 有 iOS 17 實機時補跑一輪播放量測（效能數據） |
| 耗電 | 量測期間接線充電 | 不接電源跑 30 分鐘 720p30，記錄電量下降 |
| 0.3 延遲 smoke test 的 AU 修正 | Mac 本機延遲 smoke test 用的是 AU 修正前的傳送端（2 小時 RSS 已重跑） | 需要時重跑延遲 smoke test |
| 壅塞／丟包環境 | M0 只測乾淨區網 | str0m 未開 BWE；較差的 Wi-Fi 下需評估 `enable_bwe` |

## 6. 待 Wei 決定的事項

- ~~**#4 macOS 擷取**~~：2026-10-28 H-05 完成，通過。

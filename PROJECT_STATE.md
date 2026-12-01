# PROJECT_STATE — With Mi P0 技術驗證（iPhone 優先版）

> 最後更新：2026-12-01 00:05（M3 進行中，分支 `feature/p3-projection`，最新 9a7ec83：Mac 視窗投射到模擬器 H-27 通過（fps 中位 29、無警告）；斷線故障注入 Agent 重啟／手機斷網各 10/10 自動恢復。待 Wei：D-28。進度見 `docs/m3-report.md` §2.1）
> 目標：M0 Go/No-Go 判斷。
> 指令來源：`With Mi M0 iPhone版 Claude Code 咒語.md`（以此為準，覆蓋舊版 `With Mi M0 Dispatch 咒語.md`）。
> 參考資料：`~/Desktop/withmi-p0/`（舊 repo，只讀不改；裡面的 `docs/HUMAN_TODO.md` 已過時，以本 repo 的為準）。依 Wei 2026-10-27 指示改在新 repo 重新開始，
> 所以咒語步驟 1「還原 bundle」不適用。
> 共用規則見 `docs/agent-rules.md`；需要 Wei 動手的事見 `docs/HUMAN_TODO.md`。

---

## 1. 現況

### 1.1 Repo 與環境

- 位置：`~/code/with_mi/`，分支 `spike/p0`（基底 `main`），remote：https://github.com/djayeazy/with-mi（私有）
- 主機：Mac mini M4 / 16 GB / macOS 27.0.1，代理直接在本機執行
- Xcode 27.1，授權已同意（2026-10-27）；iOS SDK 27.1；xcodegen 2.46.0
- Xcode 已登入 Apple ID（H-08 完成）；`generic/platform=iOS` 簽章建置成功，Provisioning Profile「iOS Team Provisioning Profile: tw.withmi.p0.iosshell」
- 工具鏈：Rust 1.99.1、Go 1.27.3、Node 22.22、ffmpeg 8.1（h264_videotoolbox）、Chrome 155、gh（已登入 djayeazy）
- 簽章：`Apple Development: <Apple ID> (<憑證 ID>)`，**TeamIdentifier = <TEAM_ID>**；無 Developer ID
- iPhone：測試用 iPhone XS Max（iPhone11,6），iOS 18.5，有線連接；DEVICE_ID <裝置 UDID>。另有一支無線配對的 iPhone16,2，腳本只選 physical + wired，不會選到它
- 信令埠 8090（8080 被 OpenProject 的 Docker 佔用，不得觸碰）

### 1.2 工作項目狀態

| 編號 | 內容 | 範圍 | 狀態 | 下一步／阻塞 |
|---|---|---|---|---|
| 0.1 | macOS 擷取（SCContentSharingPicker + VideoToolbox） | 做 | ⚠️ 已建置、已簽章（Apple Development） | H-05 Picker 與螢幕錄製權限 |
| 0.2 | Windows 擷取 | **deferred** | ⏸️ 延後 | — |
| 0.3 | 合成測試畫面 720p30／480p30／720p15 | 做 | ✅ 已產出（`artifacts/`，不進 git） | — |
| 0.3 | 信令伺服器 | 做 | ✅ 22/22 測試通過（新增分片重組） | — |
| 0.3 | str0m／Pion 發送端 | 做 | ✅ 建置、單元測試（4/5 項）、端到端都通過；新增 `--fps` | — |
| 0.3 | 延遲分析器 | 做 | ✅ 13 項自我測試通過（修 2 個配對錯誤、加 thermalState） | — |
| 0.3 | **2 小時 RSS 測試** | 做 | ✅ 全部 PASS：str0m 修正前／修正後、Pion；修正版暖機後斜率 −22 KB/分鐘 | — |
| 0.4 | iOS 殼 | 做 | ✅ 實機 iOS 18.5 通過；採用 UIScene（iOS 27 必要，cd6ad14）；iOS 26.2／27.0 模擬器通過 | — |
| 0.4 | **iPhone 量測套件** | 做 | ✅ 66 分鐘全部通過：720p30 29.7 fps／129 ms；30 分鐘 30 fps／75 ms、全程 nominal | `logs/42-ios-suite-str0m.out` |
| 0.3/0.4 | AU 切分錯誤 | 做 | ✅ 修正（977420b）：IDR 前 SPS/PPS/SEI 黏在前一幀，造成 iOS 每 6 秒卡 4 秒 | — |
| 0.4 | Android 殼 | **deferred** | ⏸️ 程式碼保留在 `spikes/android-shell/`，未建置 | — |
| 0.5 | 簽章驗證 | 做 | ✅ valid on disk、satisfies DR；spctl rejected（預期） | `logs/50-sign-verify.log` |
| 0.5 | 公證 | 做 | ⏸️ `ci/notarize.sh` exit=10（缺 Developer ID），**待 Developer ID 重測** | `logs/50-notarize.log` |
| — | `docs/adr/0001-webrtc-stack.md` | | ✅ 已核准，採用 str0m（D-14），數據齊全 | — |
| — | `docs/m0-report.md` | | ⚠️ 草稿：6 項中 5 項通過；#4 待 H-05 | 等 H-05 |

### 1.3 已量測的數據（煙霧測試，非 M0 判定用）

150 秒、Mac 本機 headless Chrome 接收、720p30 合成畫面：

| 堆疊 | 延遲中位數 | p95 | framesDropped | packetsLost | 原始 log |
|---|---|---|---|---|---|
| str0m | 69.5 ms | 75.5 ms | 0 | 0 | `logs/*-str0m-20261027-114110.*` |
| Pion | 40.5 ms | 43.5 ms | 0 | 0 | `logs/*-pion-20261027-114836.*` |

已查明並修正（commit 084d724）：事件迴圈在 timeout 已到期時仍阻塞 1 ms，逐封包累積。修正後 str0m 38 ms／Pion 39.5 ms（`logs/*-20261027-155907.*`、`*-160219.*`）。

### 1.4 M0 結果帳本盤點（2026-10-28，依修訂版咒語步驟 0）

帳本：`docs/m0-results.md`（唯一結果來源，規則見 `docs/agent-rules.md` §8）。修訂版咒語的 D-08／D-09／D-10 已於 2026-10-27 核准，維持「已核准」。

**已通過、不重跑**（環境指紋未變）：

| 編號 | 項目 | 依據 |
|---|---|---|
| T-01～T-03 | 單元測試 | 2026-10-28 重跑：條碼 90/90、信令 22/22、分析器 13/13 |
| T-04 | str0m 穩定性 | 8 小時 −42.7%（D-15） |
| T-05 | Pion 2 小時 | −37.2% |
| T-06～T-10 | iPhone 720p30／720p15／480p30、延遲、30 分鐘 | 66 分鐘套件 |
| T-15 | 簽章驗證 | codesign valid、spctl rejected（預期） |
| T-16 | 公證 | exit 10（預期），待 Developer ID 重測 |
| T-17 | 硬體解碼 | codec video/H264；播放中 videocodecd 14.6% CPU（閒置 0%） |
| T-19 | USB 隧道吞吐量 | 下行 299 Mbps、上行 322 Mbps |
| T-20 | WebRTC 走 USB | ICE-TCP 經 usbmuxd 可行；candidate 需宣告手機自己的 IP |
| T-21 | USB 投射 30 分鐘 | 29.9 fps、103 ms、全程 nominal |
| T-11 | iOS 17 相容（D-18） | iOS 17.0 模擬器 29 fps、secure context、D-09 橋接正常 |
| T-22 | USB 供電 | 投射 725 mW vs 不投射 538 mW，投射中電池仍在充電 |
| T-12、T-13 | macOS 擷取（H-05） | 無 bypass 警示、重建後無提示；硬體編碼 9.4／14.5 ms、28.6 fps |

**待執行**（全部需要 Wei）：

| 編號 | 項目 | 需要 Wei？ | 備註 |
|---|---|---|---|
| T-23 | 2.4 GHz 對照 | 是（手機切到 2.4 GHz） | 5 GHz 結果已有 |
| T-14／T-18 | 完整鏈、靜止畫面 | 是（每輪要按 Picker 選視窗） | 擷取程式目前只寫檔，要先接到 str0m 傳送端 |

---

## 2. 已拍板決策

> PD-xx 是產品決策，見 docs/decisions/；D-xx 是工程決策。兩套編號不同。

| 決策 | 內容 | 狀態 |
|---|---|---|
| D-01～D-06 | 咒語給定的研究結論（不用 webrtc-rs；str0m vs Pion；SCContentSharingPicker；WGC；ES2020；App 內打包網頁） | 直接採用 |
| D-07 | 無人值守時以合成測試畫面取代螢幕擷取 | 沿用 |
| D-08 | 延遲量測用幀序號條碼 + 2 Hz 取樣 | ✅ **已核准**（Wei，2026-10-27） |
| D-09 | 信令走原生 WebSocket（iOS：`URLSessionWebSocketTask` + `WKScriptMessageHandler`），網頁不直接開 `ws://` | ✅ **已核准**（Wei，2026-10-27）；iOS 實作於 `spikes/ios-shell/Sources/SignalBridge.swift` |
| D-10 | 用 Apple Development 憑證簽章，不用 ad-hoc；公證標記「待 Developer ID 重測」 | ✅ **已核准**（Wei，2026-10-27） |
| D-11 | 延遲配對：配「顯示時刻之前最近一次送出」；同一次送出被重複取樣視為凍結，只取第一次 | 本工作段新增（修正量測錯誤） |
| D-12 | iOS 原生狀態（電量、thermalState）由原生每秒推入 `window.WithMiNativeStatus`。理由：WKWebView 沒有同步呼叫原生的管道 | 本工作段新增 |
| D-13 | 範圍調整：0.2 Windows 與 0.4 Android 延後（deferred） | Wei 指示（iPhone 版咒語） |
| D-14 | WebRTC 傳送端採用 **str0m**（ADR 0001）；修正版 2 小時 RSS 重測已通過 | ✅ **已核准**（Wei，2026-10-27） |
| D-15 | 門檻 #5：AU 修正版 2 小時 RSS 依定義 +20.7%、30 分鐘窗平均 +16.5%，以 **8 小時長測** 判定 → **通過**：每小時平均 4.9～5.9 MB、斜率 −14 KB/小時、結束 vs 起始 −42.7%（`logs/memtest-str0m-20261027-235932.*`，2026-10-28 07:59 完成） | Wei，2026-10-27 |
| D-16 | M0 開草稿 PR，同時開工 M1 不需人工的部分（`feature/p1-skeleton` 先接在 `spike/p0`，M0 合併後改接 `main`） | Wei，2026-10-28 |
| D-17 | M1 先只做 iOS（含 Mac Agent）；Android 在 iOS 完成後再做（有測試機）。理由：Wei 是 iPhone 使用者；同時做兩個平台會讓檔案混亂；iOS 完成後以同 repo worktree 進行（PD-13） | Wei，2026-10-28 |
| D-18 | 手機最低支援 **iOS 17**（已驗證的最低版本；iOS 15／16 在 Xcode 27.1 無法驗證）。iOS 殼與 apps/ios 的 deployment target 改為 17.0 | ✅ Wei，2026-10-28 |
| D-19 | M1「重連」門檻：Android 用 `adb svc wifi` 自動跑 20 次判定；iOS 只手動抽測 3～5 次。電腦端製造斷線不可行（需管理員權限、會斷遠端；暫停行程法量不到真正重連） | Wei，2026-10-28 |
| PD-12 | 主測試機為 iPhone XS Max（iPhone11,6、iOS 18.5、有線）；15 Pro Max 不列為 M0 測試機 | Wei，2026-10-28 |
| PD-13 | Android 留在同一個 repo，iOS 完成後另開對話、用 git worktree 進行 | Wei，2026-10-28 |
| D-22 | M1 的 Android 門檻（配對、Agent 重啟、重連）先以 Android 16 模擬器的結果判定；找到 Android 實機後再補測，結果不同以實機為準。Android 後續工作照常進行，不等實機 | Wei，2026-10-29 |
| D-23 | M0 判定 **Go**，PR #1 合併進 main | Wei，2026-10-29 |
| D-24 | Windows 程式碼簽章憑證等 macOS 版完善後再買；M1「CI」門檻的 Windows 部分維持未簽 | Wei，2026-10-29 |

---

## 3. 待 Wei 判斷／提供的事項

見 `docs/HUMAN_TODO.md`。目前（2026-12-01）：D-28（iPhone 開發版簽章 11-16 過期：付費帳號或重裝）。H-25 暫緩（上架 Play 時再做）。

---

## 4. 下一個工作段的第一步

### M3（`feature/p3-projection`，從 main cde58e0 開出；最新 d5b69c6，CI 通過）
1. ✅ H-27（11-30）、✅ 斷線故障注入（`scripts/p3/cast-fault.sh`）。
2. 下一步：3.2 Windows（D-29：只編譯＋CI）；位元率調整；延遲量測；release 版 CPU；休眠喚醒 10 次；2 小時連續投射；視窗縮小／換螢幕／關閉與 HiDPI（要 Wei 選視窗，`scripts/p3/cast-mac.sh`）。
- 模擬器測投射：`emulator -avd withmi-api36 -no-window -no-audio -no-boot-anim -no-snapshot-save`（有視窗會吃滿 CPU 掉幀）；腳本會暫時把模擬器時區換到白天。
- With Mi 選單列有「選擇投射視窗…」。
3. iPhone 實測要先處理 D-28。
- 測試入口：`WITHMI_CAST_SYNTH=1`（合成畫面＋VideoToolbox）、`WITHMI_CAST_FILE`（M0 測試檔）、`scripts/p3/cast-emu.sh`；App 測試用環境變數 `WITHMI_DATA_DIR`／`WITHMI_HOSTS`／`WITHMI_EVENT_LOG`。

### M0（`spike/p0`，PR #1 已於 2026-10-29 合併，D-23 Go）
1. 8 小時 RSS（`logs/memtest-str0m-20261027-235932.*`，約 08:00 結束）→ 依 D-15 判定 #5，填 m0-report 與 ADR。
2. H-05 後量測 0.1 擷取 → 重建驗證權限不重跳（D-10）→ Mac 擷取 → iPhone 完整鏈 10 分鐘。
3. H-09 iOS 17 模擬器（目前磁碟空間不足，iOS 17 仍未安裝）→ D-18 決定最低版本。
4. m0-report 改正式版，PR #1 轉 Ready（不合併）。

### M1（PR #2 於 2026-10-30 合併進 main，含 Android）
Android（1.4）在 `feature/p1-android`（PD-13：同 repo、git worktree `~/code/with_mi-android`，從 `feature/p1-skeleton` 3c734e3 分出）：2026-10-29 模擬器配對、Agent 重啟 20/20、Wi-Fi 重連 20/20，實機待 H-18。建置環境：Homebrew `openjdk@17`、`~/Library/Android/sdk`（platform 36、build-tools 36、emulator、AVD `withmi-api36`）。
進度與門檻見 `docs/m1-report.md`。下一步：H-10（防火牆）→ H-11（iPhone 配對）→ 實機 Agent 重啟 20 次；H-12（CI secrets）→ 推測試 tag；iOS Wi-Fi 重連測法待 Wei 決定。

注意：
- 延遲判定用 Mac 單一時鐘（bb0cadf）。
- M1 的 Agent 預設埠 47800；M0 量測腳本用 8090；8080 是 OpenProject（不得觸碰）。
- 開發版 `withmi-agentd` 測模擬器時加 `--hosts 127.0.0.1`（區網被防火牆擋，H-10）。

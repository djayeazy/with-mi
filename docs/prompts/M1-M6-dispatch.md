# With Mi M1–M6 Dispatch 咒語

> 待修訂：Android 相關段落依 PD-13 改為 iOS 完成後在同 repo 以 worktree 進行；M2 待加入「2.0 線框先審」與自動 UI 門檻（A-5）。

> 每個里程碑一段，**一次只貼一段**，上一個里程碑的 PR 由 Wei 合併後再貼下一段。
> 所有咒語都假設 repo 裡已有 M0 產出的 `docs/agent-rules.md`（共用規則）、`PROJECT_STATE.md`、`docs/HUMAN_TODO.md`、`docs/adr/`。
> 貼上前把 `<>` 欄位換成實際內容。

---

## M1：基礎骨架可連線（P1）

```
# 任務：With Mi — P1 基礎骨架（目標：M1）

## 開始前
1. 讀 docs/agent-rules.md、PROJECT_STATE.md、docs/m0-report.md、docs/adr/。
2. 確認 M0 已合併到 main，並採用 M0 選定的 WebRTC 堆疊與手機最低版本。若 M0 有未決事項，先列入 docs/HUMAN_TODO.md 再繼續不受影響的部分。
3. 開分支 feature/p1-skeleton。

## 範圍
建立正式的產品骨架（取代 spikes/），不做任何 Widget 或投射功能。

| 編號 | 內容 |
|---|---|
| 1.1 | Monorepo：apps/agent（Tauri 2 + Rust）、apps/android（Kotlin）、apps/ios（Swift）、packages/web（手機端畫面，ES2020 上限）、packages/protocol（訊息 schema）。系統匣、開機自啟、設定儲存 |
| 1.2 | axum WebSocket 伺服器；訊息封包格式與 schema 版本協商（hello 交握，雙方回報版本與能力） |
| 1.3 | QR 配對：一次性密鑰約 2 分鐘失效，換發長效 token；憑證指紋 pinning；mDNS 廣播；macOS／iOS 本機網路權限引導頁 |
| 1.4 | Android 殼：WebView + WebViewAssetLoader、keepScreenOn、Android 15 edge-to-edge insets、onRenderProcessGone 時重建 WebView；minSdk 24、targetSdk 36 |
| 1.5 | iOS 殼：WKWebView、isIdleTimerDisabled、NSLocalNetworkUsageDescription、NSBonjourServices |
| 1.6 | 重連狀態機：心跳、指數退避加 jitter、IP 變更後重新解析、AP 隔離偵測與提示畫面 |
| 1.7 | CI：GitHub Actions macOS／Windows 矩陣建置、簽章 secrets、updater 金鑰、Android 與 iOS 建置 job |
| 1.8 | 保留 M0 的遙測通道，正式化為 debug 面板與 log 檔，後續所有驗收都靠它 |

## 無人值守
依 docs/agent-rules.md。可以無人完成的：1.1、1.2、1.6、1.7（secrets 除外）、Android 端全部（adb 安裝與自動化測試）、配對流程的自動化測試（用模擬客戶端）。需要我的：iOS 首次配對與本機網路權限、CI secrets 填入、macOS 本機網路權限。

## M1 驗收門檻
| 指標 | 條件 | 驗證方式 |
|---|---|---|
| 配對 | 簽章版 Agent 與 Android、iOS 各一台用 QR 配對成功 | 配對 log |
| 重連 | 手機斷 Wi-Fi 30 秒後恢復，10 秒內自動重連 | Android 用 adb svc wifi 自動跑 20 次，成功率 100% |
| Agent 重啟 | Agent 重啟後手機 10 秒內自動重連 | 自動腳本 20 次 |
| 安全 | 錯誤 token、過期密鑰、指紋不符都被拒絕 | 自動化測試 |
| CI | 推 tag 產出已簽章的 macOS 安裝檔與 Windows 安裝檔（Windows 可暫時未簽章） | Actions 紀錄 |

## 交付
docs/m1-report.md、更新 PROJECT_STATE.md 與 docs/HUMAN_TODO.md、PR（feature/p1-skeleton → main），不要自行合併。
```

---

## M2：CarPlay 介面 + Widget MVP（P2）

```
# 任務：With Mi — P2 CarPlay 介面與 Widget（目標：M2）

## 開始前
讀 docs/agent-rules.md、PROJECT_STATE.md、docs/m1-report.md。確認 M1 已合併。開分支 feature/p2-ui-widgets。

## 介面規格（CarPlay 模式）
- 固定橫向、深色主題（true black 背景，靜態標籤用灰字）。
- 左側固定 Dock：時鐘、連線狀態、最近 3 個 Widget、格狀頁入口；觸控目標 ≥ 76 dp。
- 三種畫面：Dashboard（1 大 2 小卡片）、App 格狀頁（大圖示）、全螢幕 Widget。
- 卡片三層結構：標題、主值、副值；重要資訊放上半部；可互動與不可互動元素用不同顏色。
- 互動：點卡片放大成全螢幕；長按卡片只能換 Widget；左右滑切換 Scene；夜間自動變暗。
- 動畫只用 transform 與 opacity；以 Android 7 WebView 維持 60fps 為目標。

## 工作項目
| 編號 | 內容 |
|---|---|
| 2.1 | 設計系統：顏色 token、5 種卡片模板（數值、清單、媒體、視訊、時鐘） |
| 2.2 | Dashboard、格狀頁、全螢幕、頁面導覽、Scene 切換 |
| 2.3 | 電腦端版面設定（簡化版）：每個卡槽選 Widget 與排序，不做自由拖放 |
| 2.4 | 時鐘＋天氣：中央氣象署 API，Agent 端快取 10–30 分鐘，註明資料來源；API key 從設定讀取 |
| 2.5 | 系統監控：sysinfo（CPU/RAM/網路/磁碟）、macmon（Apple Silicon GPU）、PDH 與 NVML（Windows GPU）；AMD/Intel GPU 溫度顯示 N/A |
| 2.6 | 媒體控制：Windows SMTC；macOS mediaremote-adapter（啟動時先跑 test），失敗退回 AppleScript；專輯封面傳輸 |
| 2.7 | 行事曆：macOS EventKit；ICS 網址（跨平台） |
| 2.8 | 台股：MIS 端點每 5–10 秒輪詢，收盤後用收盤資料；失敗時退避 |
| 2.9 | 相簿：本機資料夾輪播 |
| 2.10 | 介面截圖：每完成一個畫面，用 adb 從 Android 截圖存到 docs/screenshots/，供我審查 |

## 無人值守
介面與 Widget 程式碼、Android 實機截圖、8 小時自動測試都可以無人完成。需要我的：介面審查（集中在 docs/HUMAN_TODO.md，附截圖路徑，我回覆後再改）、macOS 行事曆與 Automation 權限、中央氣象署 API key（若尚未提供）。等待審查期間繼續做其他 Widget，不要停下。

## M2 驗收門檻
| 指標 | 條件 | 驗證方式 |
|---|---|---|
| 穩定性 | 7 種 Widget 在 3 台測試機連續運作 8 小時無當機、無記憶體持續成長 | 遙測 log |
| Agent 資源 | 閒置 CPU < 2%、RAM < 150 MB | 每分鐘取樣 8 小時 |
| 畫面效能 | Android 7 機 Dashboard 捲動與切頁 ≥ 50 fps | 遙測 |
| 介面 | 我已審查通過（docs/HUMAN_TODO.md 中標記完成） | — |
| 發佈 | Android 內測版 AAB 建置完成，可上傳 Play 封閉測試軌道 | CI 產物 |

## 交付
docs/m2-report.md、截圖、更新 PROJECT_STATE.md 與 docs/HUMAN_TODO.md、PR，不要自行合併。
```

---

## M3：視窗投射 Beta（P3）

```
# 任務：With Mi — P3 視窗投射產品化（目標：M3）

## 開始前
讀 docs/agent-rules.md、PROJECT_STATE.md、docs/m0-report.md（投射量測與選型）、docs/m2-report.md。確認 M2 已合併。開分支 feature/p3-projection。以 M0 的雛形為參考重寫成正式模組，不直接搬 spikes/ 程式碼。

## 工作項目
| 編號 | 內容 |
|---|---|
| 3.1 | macOS 擷取模組：SCContentSharingPicker、重新選取 UX、視窗關閉／縮小／移到其他螢幕的處理、HiDPI 縮放 |
| 3.2 | Windows 擷取模組：GPU 編碼器備援順序 NVENC → AMF → QSV → MF → 軟體編碼，自動偵測 |
| 3.3 | WebRTC 管線：ICE restart、斷線重連、依網路調整位元率、依機型分級（720p30／720p15／480p，門檻用 M0 數據） |
| 3.4 | 手機端：視訊卡片（嵌入 Dashboard 大卡）與全螢幕投射，觸控回傳先不做 |
| 3.5 | macOS 螢幕錄製權限引導頁，以及權限被拒或過期時的提示 |
| 3.6 | 故障注入：投射中斷 Wi-Fi、電腦休眠喚醒（macOS 用 pmset、Windows 用排程喚醒）、Agent 重啟 |

## 無人值守
Windows 端可透過 SSH 全部無人完成（用測試視窗如記事本或瀏覽器）；Android 端接收與故障注入可無人完成；macOS 端寫完並用合成來源測試管線。需要我的：macOS Picker 選取視窗、多螢幕與 HiDPI 的目視確認、iPhone 上確認畫面。集中列入 docs/HUMAN_TODO.md。

## M3 驗收門檻
| 指標 | 條件 | 驗證方式 |
|---|---|---|
| 連續投射 | macOS 與 Windows 各投射 1 個視窗到最舊目標機，連續 2 小時不中斷 | 遙測 log |
| 休眠恢復 | 電腦休眠喚醒後 10 秒內自動恢復投射 | 自動腳本 10 次 |
| 畫質 | 各機型達到 M0 訂下的分級 fps | 遙測 |
| 資源 | 投射期間 Agent CPU 不超過 M0 訂下的預算 | 取樣 |
| 時間盒 | P3 第 4 週仍未達標時停下，回報並建議把 HiDPI 與多螢幕移到 v1.x | — |

## 交付
docs/m3-report.md、更新 PROJECT_STATE.md 與 docs/HUMAN_TODO.md、PR，不要自行合併。
```

---

## M4：舊機照護與功能凍結（P4）

```
# 任務：With Mi — P4 舊機照護／Kiosk（目標：M4 功能凍結）

## 開始前
讀 docs/agent-rules.md、PROJECT_STATE.md、docs/m3-report.md。確認 M3 已合併。開分支 feature/p4-device-care。

## 工作項目
| 編號 | 內容 |
|---|---|
| 4.1 | 防烙印：每 2–5 分鐘整體位移 ±2–8 px；閒置時調暗 Dock；夜間排程變暗或關螢幕（時段可設定） |
| 4.2 | 電池面板：電量與溫度，超過 40 °C 警告；依手機品牌顯示開啟充電上限的說明（Samsung 85%／80%、Pixel 80%；iPhone 14 以前沒有硬性上限，建議智慧插座） |
| 4.3 | Android Dashboard 模式：可設為 Home launcher 以開機自啟；OEM 省電殺程序的設定說明；處理 Android 15 開機前景服務限制 |
| 4.4 | iOS：引導式存取設定說明；重開機後的「點一下恢復」重連畫面 |
| 4.5 | Demo 模式：不連電腦也能用範例資料展示所有 Widget 與投射示意，供 App Store 審查使用 |
| 4.6 | 功能凍結檢查：列出所有功能與 v1.0 範圍對照，標記延後到 v1.x 的項目 |

## 無人值守
4.1、4.2、4.5、4.6 與 Android 端可無人完成並用 adb 驗證（含 Home launcher 設定與重開機自啟測試）。需要我的：iPhone 引導式存取實測、各品牌說明文字的確認。

## M4 驗收門檻
| 指標 | 條件 | 驗證方式 |
|---|---|---|
| 防烙印 | 位移與夜間排程依設定觸發 | 遙測 log 與截圖 |
| 溫度警告 | 模擬 41 °C 時出現警告 | 自動化測試 |
| 開機自啟 | Android 重開機後 60 秒內自動進入 Dashboard 並連線 | adb reboot 測試 5 次 |
| Demo 模式 | 未配對時可完整展示 | 截圖 |
| 功能凍結 | docs/v1-scope.md 完成，我已確認 | — |

## 交付
docs/m4-report.md、docs/v1-scope.md、更新 PROJECT_STATE.md 與 docs/HUMAN_TODO.md、PR，不要自行合併。M4 合併後不再新增功能，只修 bug 與調校。
```

---

## M5：強化與 RC（P5）

```
# 任務：With Mi — P5 強化與公開 Beta（目標：M5 RC）

## 開始前
讀 docs/agent-rules.md、PROJECT_STATE.md、docs/m4-report.md、docs/v1-scope.md。確認 M4 已合併。開分支 release/v1.0-rc。**此階段不新增功能。**

## 工作項目
| 編號 | 內容 |
|---|---|
| 5.1 | Sentry 整合：Rust、JS、Kotlin、Swift，含 release 與 crash-free 統計 |
| 5.2 | 故障注入腳本整合成一鍵測試（斷 Wi-Fi、電腦休眠、Agent 重啟、IP 變更）；在測試矩陣上跑 24 小時浸泡測試 |
| 5.3 | 舊機效能調校：記憶體、重繪、WebRTC 解碼溫度 |
| 5.4 | Windows NSIS／MSI 安裝檔與 OV 簽章、macOS 最終公證、自動更新上線 |
| 5.5 | 隱私權政策、商店文案與截圖（含 Demo 影片腳本）、台灣繁體中文在地化檢查 |
| 5.6 | Beta 回饋修正（回饋來源見 docs/HUMAN_TODO.md） |
| 5.7 | 送審資料準備：TestFlight 外部測試版、Play 封閉測試版 |

## 無人值守
5.1–5.3、5.5 草稿、5.7 建置都可無人完成；24 小時浸泡測試直接在無人時跑。需要我的：Windows OV 簽章（硬體金鑰或雲端簽章授權）、TestFlight 與 Play 上傳送出、文案審查、iPhone 端浸泡測試的啟動。

## M5 驗收門檻（RC）
| 指標 | 條件 | 驗證方式 |
|---|---|---|
| 浸泡測試 | 最舊 Android 與 iPhone 連續 24 小時無當機、記憶體成長 < 10% | 遙測 log |
| 重連 | 四種故障情境各 20 次，10 秒內恢復成功率 ≥ 99% | 一鍵測試報告 |
| Crash-free | Beta 期間 ≥ 99.5%（v1.0 目標 99.9%） | Sentry |
| Agent 資源 | 閒置 CPU < 2%、RAM < 150 MB | 取樣 |
| 簽章 | macOS 公證通過；Windows 安裝檔已 OV 簽章 | 驗證指令輸出 |
| Bug | 無 P0／P1 等級未結 bug | issue 清單 |

## 交付
docs/m5-report.md、商店素材資料夾、更新 PROJECT_STATE.md 與 docs/HUMAN_TODO.md、PR，不要自行合併。
```

---

## M6：v1.0 上架（P6）

```
# 任務：With Mi — P6 上架發佈（目標：M6 v1.0 GA）

## 開始前
讀 docs/agent-rules.md、PROJECT_STATE.md、docs/m5-report.md。確認 M5 已合併、Play 封閉測試已滿 14 天且 12 人以上（狀態見 docs/HUMAN_TODO.md，未滿則先做其他項目）。

## 工作項目
| 編號 | 內容 |
|---|---|
| 6.1 | App Store 送審資料：審查備註（說明需要電腦端 Agent、附 Demo 模式操作步驟與 Demo 影片）、隱私權標籤、截圖 |
| 6.2 | Google Play 正式版資料：商店頁、資料安全表單草稿 |
| 6.3 | 官網下載頁與 GitHub Release（macOS dmg、Windows 安裝檔、更新資訊） |
| 6.4 | 審查退件應對：收到退件內容後，分析條款、修正並準備回覆草稿 |
| 6.5 | v1.0 tag、CHANGELOG |
| 6.6 | 上架後 72 小時監看 Sentry，每 12 小時整理一次報告 |

## 無人值守
6.1–6.3、6.5 的資料與建置、6.6 的監看與報告都可無人完成。需要我的：App Store 與 Play 的送出按鈕、審查回覆的最終送出、官網發佈確認。

## M6 驗收門檻
| 指標 | 條件 |
|---|---|
| 上架 | App Store、Google Play 正式版上架；macOS 與 Windows 安裝檔可從官網與 GitHub Release 下載 |
| 穩定性 | 上架後 72 小時 crash-free ≥ 99.9% |
| 文件 | PROJECT_STATE.md 更新為「v1.0 已發佈」，列出 v1.x 待辦 |

## 交付
docs/m6-report.md、v1.0 tag、更新 PROJECT_STATE.md 與 docs/HUMAN_TODO.md。
```

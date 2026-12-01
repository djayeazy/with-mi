# HUMAN_TODO — 需要 Wei 本人動手的事項

> 更新時間：2026-11-11 20:45
> 排序原則：先分「遠端可做／回家才能做」，同一區內依「坐下來一次做完」排序，不是依重要性。
> Wei 白天在公司，只能遠端連回 Mac mini。**沒有必要遠端做的，一律等回家。**

## 2026-11-11 新增（M3 視窗投射）

| 順序 | 項目 | 約幾分鐘 | 內容 |
|---|---|---|---|
| ✅ | D-29 M3 的 Windows 怎麼驗證（Wei 11-11 選 (a)） | — | 規格假設有 Windows 機器可用 SSH 無人測試，但目前沒有。(a) 先寫好 Windows 擷取與編碼，只做編譯與 CI 檢查，實測等有機器再補，驗收報告標註「Windows 未實測」（代理建議）；(b) Wei 準備一台 Windows 電腦，開 OpenSSH 伺服器給代理連；(c) M3 只做 macOS，Windows 整項移到之後 |
| ✅ | H-27 macOS 選一個視窗投射到模擬器 | — | Wei 11-30 從選單列選視窗：選取後沒有警告或權限詢問，選單列有紫色錄影圖示；模擬器 fps 中位 29、掉包 0 |
| 2 | macOS Picker 換視窗、iPhone 確認畫面 | 10 | H-27 通過後做；iPhone 要先處理 D-28 |

## 2026-11-05 新增

| 順序 | 項目 | 約幾分鐘 | 內容 |
|---|---|---|---|
| ✅ | D-27 mediaremote-adapter | — | Wei 11-09 選 (a) 加，並同意下載 v0.7.7 原始碼；已實作 |
| ✅ | H-26 設定視窗、EventKit | — | Wei 11-09 21:36 存檔成功、行事曆權限按「好」；手機上看真實行程還沒做（App 沒配對手機） |
| ⏸ | H-25 建立 Android 上傳金鑰 | 15 | Wei 11-09：先跳過，要上架 Play 時再做（見區段 A「H-25」） |
| 4 | D-28 iOS 開發版每 7 天過期 | 1 | 免費 Apple 帳號簽的 App 只能用 7 天（這次到 11-16 22:31）。(a) 加入 Apple Developer Program（每年 US$99），簽章一年；(b) 維持免費，過期時接上 iPhone 解鎖，請代理跑 `scripts/p1/ios-install.sh` 重裝 |

## 今天的安排（2026-10-30）

| 順序 | 項目 | 約幾分鐘 | 內容 |
|---|---|---|---|
| ✅ | H-20 M2 介面審查 | — | Wei 10-30 回覆「通過」 |
| ✅ | D-25 | — | Wei 10-30：1 選 (b) 手機長按可換 Widget、2 選 (a) Dock 維持 72 px；已實作 |
| ✅ | H-24 GitHub Actions 帳單 | — | Wei 11-09 看過付款方式與花費上限，沒有問題 |
| ✅ | H-21 中央氣象署 API key | — | Wei 11-09 填進 App 設定，iPhone 上天氣卡正常 |
| 3 | H-22 macOS「自動化」權限（回家做） | 2 | 見區段 C「H-22」：讓 Agent 讀寫「音樂」App 的播放狀態 |
| ✅ | M2 開工 | — | Wei 10-30 指示「先做 M2」，分支 `feature/p2-ui-widgets` |
| ✅ | M1 PR #2 | — | Wei 看過後指示合併（10-30） |
| 1 ✅ | 清 Xcode 檔案 | — | Wei 10-29 自己處理完 |
| 2 ✅ | M0 Go/No-Go 與 PR #1（10-29：Go，已合併，D-23） | — | 代理把 m0-report 改正式版、PR #1 改成可審查後，由你看報告決定 Go，並自己合併 PR #1 |
| 3 ✅ | M1 收尾（10-29：合併 Android 分支、開 M1 PR） | — | 代理整理 m1-report 正式版後，回覆是否合併 `feature/p1-android`、開 M1 PR |
| ✅ | Windows 程式碼簽章憑證 | — | D-24：等 macOS 版完善再買 |
| ✅ | D-26 測試用模擬器 `withmi-lnp`（1.8 GB）要不要刪 | — | Wei 10-30：先留著；磁碟可用低於 3 GB 時代理停下通知 |
| — | H-18 Android 實機、H-16 2.4 GHz | — | 有空或有手機再做（不急） |

---

## 區段 A：只要回覆（隨時可做）

### D-27 macOS 媒體控制要不要加 mediaremote-adapter（✅ 11-09 Wei 選 (a)）

| 欄位 | 內容 |
|---|---|
| 要做的決定 | (a) 加：代理從 GitHub 下載 `ungive/mediaremote-adapter` 原始碼（第三方、BSD 授權），編譯後隨 App 打包，瀏覽器等所有 App 的播放都讀得到，也有封面。(b) 先不加：維持 AppleScript，只支援 Spotify 與「音樂」 |
| 代理的建議 | (a)。規格本來就要求，但它靠 macOS 私有框架，每次 macOS 更新都可能失效，所以保留 AppleScript 當退路 |
| 原因 | 要下載第三方程式並在這台電腦執行，需要你同意 |
| 預估分鐘數 | 1 |
| 做完後代理會接著做 | (a) 下載、編譯、打包、實測 |

### H-26 打開 With Mi App 看設定視窗、開 EventKit（✅ 11-09）

| 欄位 | 內容 |
|---|---|
| 要做的動作 | 1. 打開 `target/debug/bundle/macos/With Mi.app`。2. 在視窗裡改一個場景的大卡，按「儲存」，確認出現「已儲存」。3. 勾「同時讀取這台 Mac 的行事曆」，按「儲存」，約 30 秒內系統會跳權限詢問，按「好」。4. 回覆結果。或者：允許代理控制 With Mi 視窗（11-05 的請求被拒絕或沒人回應），第 2 步由代理做 |
| 原因 | 行事曆權限要你本人同意；真實視窗的存檔還沒驗證 |
| 預估分鐘數 | 5 |
| 做完後代理會接著做 | 確認手機上出現你的真實行程 |
| 備註 | 11-05 代理啟動過一次 App，所以 `~/Library/Application Support/tw.withmi.agent` 多了設定資料（之前沒有）。App 目前沒有在執行 |

### H-25 建立 Android 上傳金鑰（要上傳 Play 才需要）

| 欄位 | 內容 |
|---|---|
| 要做的動作 | 1. 終端機執行 `keytool -genkeypair -v -keystore upload.jks -keyalg RSA -keysize 2048 -validity 10000 -alias upload`，自己設密碼。2. 把 `upload.jks` 備份到安全的地方，遺失會很麻煩。3. GitHub repo → Settings → Secrets and variables → Actions，新增 `ANDROID_UPLOAD_KEYSTORE_BASE64`（`base64 -i upload.jks` 的輸出）、`ANDROID_UPLOAD_STORE_PASSWORD`、`ANDROID_UPLOAD_KEY_ALIAS`（`upload`）、`ANDROID_UPLOAD_KEY_PASSWORD` |
| 原因 | 金鑰與密碼代理不經手 |
| 預估分鐘數 | 15 |
| 做完後代理會接著做 | CI 產出已簽章 AAB，你再上傳到 Play 封閉測試軌道 |

### H-20 ✅ M2 介面審查（M2 門檻「介面」）（Wei 2026-10-30：通過）

| 欄位 | 內容 |
|---|---|
| 要做的動作 | 看下列截圖，回覆「通過」或要改的地方（哪張、改什麼）。截圖是 Android 16 模擬器（2400×1080）接真的 Agent 拍的，數值是實際資料（天氣待 H-21、媒體待 H-22，所以那兩張卡是提示文字） |
| 截圖 | `docs/screenshots/m2-emu-work.png`（工作）、`m2-emu-leisure.png`（休閒）、`m2-emu-compute.png`（運算）、`m2-emu-photos.png`（相簿）、`m2-emu-meeting.png`（會議前 10 分鐘行事曆升為大卡）、`m2-emu-grid.png`（格狀頁）、`m2-emu-detail-sysmon.png`（系統監控全螢幕詳情） |
| 夜間畫面 | 模擬器時間不在 22:00–06:00，沒拍到；瀏覽器開 `packages/web/index.html?demo&night` 可看（與線框第 5 張相同） |
| 預估分鐘數 | 10 |
| 做完後代理會接著做 | 依意見修改、重拍；通過後把 M2「介面」門檻標記完成 |

### D-25 ✅ 線框與 M2 規格衝突的兩處（Wei 2026-10-30：1 → (b)、2 → (a)）

| 欄位 | 內容 |
|---|---|
| 1. 長按卡片換 Widget | M2 規格寫「長按卡片只能換 Widget」，線框寫「手機端不做任何設定」。目前**照線框**：手機不能換，版面在電腦端設定視窗改（2.3）。選項：(a) 照線框，手機完全不設定（代理建議：避免看板被誤觸改掉）(b) 照規格，手機長按可換 Widget，改完同步回電腦 |
| 2. Dock 按鈕大小 | M2 規格寫觸控目標 ≥ 76 dp，線框 Dock 按鈕是 72 px。目前**照線框 72**。選項：(a) 維持 72（代理建議：差 4 px，橫向 390 高的手機放 3 顆剛好）(b) 改 76 |
| 預估分鐘數 | 1 |

### H-24 GitHub Actions 沒有執行：付款失敗或花費上限不足（✅ 11-09 Wei 確認沒問題）

| 欄位 | 內容 |
|---|---|
| 現象 | 10-30 推 `feature/p2-ui-widgets` 的兩次 CI（run 40972289111、40978360326）五個 job 都沒開始跑，GitHub 標註：「The job was not started because recent account payments have failed or your spending limit needs to be increased」。不是程式錯誤（本機 Rust、Swift、Kotlin 測試與 iOS／Android 建置都通過） |
| 要做的動作 | 1. GitHub 右上頭像 → Settings → Billing and licensing<br>2. 看「Payment information」付款方式是否失效，有就更新<br>3. 看「Budgets／Spending limit」中 Actions 的上限：私有 repo 的 macOS runner 以 10 倍計算分鐘數，每次 CI 跑 3 個 macOS job，額度用得很快；可提高上限，或告訴代理改成只在開 PR 時跑 macOS job<br>4. 處理完回覆代理 |
| 原因 | 帳單與付款只能你本人處理 |
| 預估分鐘數 | 5 |
| 做完後代理會接著做 | 重跑 CI（`gh run rerun 40978360326 --failed`），確認全綠 |

### H-21 中央氣象署 API key（天氣 Widget 2.4）（✅ 11-09）

| 欄位 | 內容 |
|---|---|
| 要做的動作 | 1. 到 https://opendata.cwa.gov.tw 註冊會員並登入<br>2. 右上「取得授權碼」，複製 API key（CWA- 開頭）<br>3. 正式版：開 With Mi 設定視窗 →「資料來源」→ 貼上 key、選縣市 → 儲存<br>   目前測試用的是無頭 Agent：用文字編輯器打開 `~/code/with_mi/build/p2-agent-data/settings.json`，把 `"cwa_api_key": ""` 的引號裡填上 key、`"weather_county"` 改成你要的縣市，存檔後告訴代理 |
| 原因 | API key 屬於你的帳號憑證，代理不經手 |
| 預估分鐘數 | 5 |
| 做完後代理會接著做 | 重啟 Agent，實測天氣資料格式（目前只用自製樣本測過解析）、重拍休閒場景 |

### H-23（選做）行事曆 ICS 網址

| 欄位 | 內容 |
|---|---|
| 要做的動作 | Google 日曆：網頁版 → 設定 → 點左側你的日曆 →「整合日曆」→ 複製「iCal 格式的私人網址」，照 H-21 第 3 步填進「行事曆 ICS 網址」（設定檔欄位 `ics_urls`） |
| 原因 | 私人網址等同讀取權限，由你自己填 |
| 預估分鐘數 | 3 |
| 做完後代理會接著做 | 用你的真實行程測重複行程與時區；macOS 內建「行事曆」（EventKit）見 H-26 |

### D-20 ✅ 追認：代理已自動同意 Android SDK 授權條款（Wei 2026-10-29：(a) 追認）

| 欄位 | 內容 |
|---|---|
| 背景 | 10-29 安裝 Android 開發工具時，代理用 `sdkmanager --licenses` 一次同意了 Android SDK 的授權條款，**事先沒有問你**（依規則應先問）。已記在 agent-log 10:40 |
| 選項 | (a) 追認，照常使用<br>(b) 不同意：代理刪除 `~/Library/Android/sdk/licenses`，Android 之後無法建置，H-18 與 Android 後續工作暫停 |
| 代理建議 | (a)：Android 開發一定要同意這份條款，只是應該先問你 |
| 預估分鐘數 | 1 |

### D-21 ✅ 磁碟空間剩約 6 GB，Android 開發工具要不要留（Wei 2026-10-29：(a) 全部保留，另清 Xcode 下載的檔案）

| 欄位 | 內容 |
|---|---|
| 背景 | 10-29 安裝 Android 開發工具共約 9.5 GB（Android SDK 6.2 GB、模擬器 1.8 GB、Gradle 快取 1.2 GB），磁碟可用空間剩約 6 GB。iOS 建置、Xcode 快取也會再吃空間 |
| 選項 | (a) 全部保留到 H-18 實機測完，之後再決定<br>(b) 現在刪模擬器（約 1.8 GB），Android 只用實機測<br>(c) 你清出其他空間（例如舊的 Xcode 模擬器、下載資料夾） |
| 代理建議 | (a)：H-18 前模擬器還可能用來重現問題；代理會在空間低於 3 GB 時停下通知 |
| 預估分鐘數 | 1 |


### D-19 ✅ iOS「斷 Wi-Fi 30 秒」重連要怎麼測（M1 門檻「重連」）

| 欄位 | 內容 |
|---|---|
| 背景 | Android 可用 `adb svc wifi` 自動切 Wi-Fi，iOS 沒有對應指令 |
| 選項 | (a) 回家後手動切 Wi-Fi 20 次（約 20 分鐘）<br>(b) ~~從 Mac 端製造斷線~~：Mac mini 是有線網路，需要管理員權限且會切斷遠端連線；不需權限的替代法實測無效（見 m1-report §3），**不建議**<br>(c) 等 Android（D-17）用 adb 自動跑 20 次，iOS 只手動抽測 3～5 次 |
| 代理建議 | (c)：自動化數據可信度高，iOS 抽測補足平台差異 |
| 決定 | **(c)**（Wei，2026-10-28） |
| 做完後代理會接著做 | 依選項寫測試腳本，更新 `docs/m1-report.md` §3 |

### D-18 ✅ 手機最低支援 iOS 版本要定在哪一版（M0 門檻 #6、T-11）

| 欄位 | 內容 |
|---|---|
| 背景 | 原定最低支援 iOS 15。2026-10-28 已在 iOS 17.0 模擬器驗證通過（29 fps、secure context、原生信令橋接都正常，見 `docs/m0-results.md` T-11）。iOS 15、16 的模擬器在 Xcode 27.1 無法下載，手邊也沒有 iOS 15～17 的實機，所以 15、16 無法驗證 |
| 選項 | (a) **最低支援 iOS 17**：已驗證的最低版本，App 的 deployment target 改成 17.0<br>(b) **維持 iOS 15**：App 照樣可以裝在 15、16，但沒有驗證過，出問題要等使用者回報<br>(c) **維持 iOS 15，但先找一支 iOS 15～16 的實機**驗證後再定（例如借舊 iPhone，接上 Mac 後由代理自動跑） |
| 代理建議 | (a)：只承諾驗證過的版本；iOS 17 支援 iPhone XS／XR（2018）以後的機型，你的測試機 iPhone XS Max 也在內 |
| 決定 | **(a) 最低支援 iOS 17**（Wei，2026-10-28） |
| 預估分鐘數 | 回覆選項即可（1 分鐘） |
| 做完後代理會接著做 | 依選項改 iOS 殼與 `apps/ios` 的 deployment target、更新 m0-report #6 與 m1-report「最低支援版本」、帳本 T-11 改為最終狀態 |

## 區段 C：回家才能做（需要 iPhone 或實體操作）

### H-22 macOS「自動化」權限：讓 Agent 控制「音樂」App（媒體 Widget 2.6）

| 欄位 | 內容 |
|---|---|
| 要做的動作 | 1. 在 Mac mini 打開「音樂」App 播一首歌（有 Spotify 也可以用 Spotify）<br>2. 螢幕跳出「“withmi-agentd”想要控制“音樂”」（或「終端機」）時按「好」<br>3. 沒跳出來：系統設定 → 隱私權與安全性 → 自動化 → 找到 withmi-agentd（或終端機），勾選「音樂」 |
| 原因 | macOS 權限彈窗只能本人在螢幕前按（agent-rules §6-1） |
| 預估分鐘數 | 2 |
| 做完後代理會接著做 | 測播放／暫停／上下首與曲名、進度顯示，重拍休閒場景 |

建議順序：見最上方「今晚的安排」。H-15、H-10、H-11、H-05、H-13、H-14 已完成。

### H-10 ✅ macOS 防火牆允許 With Mi Agent 接收連線（2026-10-28：清單已是「允許」，實機由區網連入成功）

| 欄位 | 內容 |
|---|---|
| 動作 | 1) 執行 `~/code/with_mi/target/debug/withmi-agentd --data ~/code/with_mi/build/p1-agent-data --port 47800`（代理會先重新建置好） 2) 跳出「是否允許傳入連線」→ 按「允許」（之前已忽略的話：系統設定 → 網路 → 防火牆 → 選項 → 把 withmi-agentd 設為允許） |
| 預估分鐘數 | 2 |
| 為什麼要回家 | 和 H-11 連著做才有意義；單獨做完也測不了 |
| 做完後代理會接著做 | iPhone 實機配對 |
| 注意 | 開發版每次重建都是新執行檔，可能要再允許一次；正式版簽章後只需一次 |

### H-15 ✅ 在 Xcode 重新登入 Apple ID（H-11 的前置；2026-10-28 完成）

| 欄位 | 內容 |
|---|---|
| 背景 | 2026-10-28 18:43 建置 With Mi App（`tw.withmi.app`）失敗：「No Accounts」、找不到 `tw.withmi.app` 的 provisioning profile。Xcode 的帳號清單是空的（H-08 10-27 登入過，原因不明）。M0 的殼（`tw.withmi.p0.iosshell`）還能建置，是因為它的 profile 之前已下載、快取到 11-03 |
| 動作 | 打開 Xcode → 設定（Cmd+,）→ Accounts → 左下「+」→ Apple Account → 用 <Apple ID> 登入 → 登入後看到 Team「<憑證 ID>」或你的名字就完成 |
| 預估分鐘數 | 2 |
| 做完後代理會接著做 | 重跑 `scripts/p1/ios-install.sh` 建置安裝 With Mi App，接著 H-11 配對 |
| 注意 | 代理不代為處理 Apple ID 登入與密碼 |

### H-11 ✅ iPhone 安裝 With Mi 並掃 QR 配對（M1 門檻「配對」；2026-10-28 完成：配對成功、Agent 重啟 20/20、Wi-Fi 重連抽測 5/5，見 `docs/m1-report.md`）

| 欄位 | 內容 |
|---|---|
| 動作 | iPhone 接上 Mac 並解鎖，告訴代理。代理執行 `scripts/p1/ios-install.sh`（建置＋安裝＋啟動）與 `scripts/p1/pair-device.sh`（終端機顯示 QR，有效 120 秒）後：1) 在 With Mi 按「掃描 QR 配對」→ 允許相機 2) 掃 QR 3) 允許「本機網路」 |
| 預估分鐘數 | 5 |
| 做完後代理會接著做 | Agent 重啟 20 次重連測試（實機，約 3 分鐘，iPhone 保持解鎖、App 在前景）；iOS Wi-Fi 重連手動抽測 3～5 次（D-19 = c，用 `wifi-reconnect-test.sh manual`） |

### H-05 ✅ 0.1 macOS 擷取：Picker 選視窗與螢幕錄製權限（門檻 #4；2026-10-28 完成：無 bypass 警示、重建後無提示，見 `docs/m0-results.md` T-12、T-13）

| 欄位 | 內容 |
|---|---|
| 動作 | 1) 執行 `~/code/with_mi/spikes/mac-capture/build/mac-capture.app/Contents/MacOS/mac-capture --duration 30 --profile baseline --size 1280x720 --out ~/code/with_mi/artifacts/mac-capture.h264 --log ~/code/with_mi/logs/01-mac-capture.log` 2) 跳出「螢幕錄製」請求 → 允許 3) Picker 出現 → 選一個視窗 4) **用眼睛確認**有沒有 bypass 警示或異常提示，回覆給代理 |
| 預估分鐘數 | 5 |
| 為什麼要回家 | 遠端螢幕共享時，系統的錄製提示與 Picker 行為可能和本機不同，影響第 4 步判斷 |
| 做完後代理會接著做 | 讀 log 取得硬體編碼、編碼耗時、fps、位元率；重建後再啟動，檢查權限是否重跳（D-10）；串成 Mac 擷取 → iPhone 完整鏈 10 分鐘；寫 M0 Go/No-Go |

### H-13 ✅ USB 供電與 Wi-Fi 頻段（T-22、T-23；2026-10-28 完成：T-22 通過，頻段為 5 GHz。T-23 的 2.4 GHz 對照見 H-16）

| 欄位 | 內容 |
|---|---|
| 動作 | 1) 確認 iPhone 接在 Mac mini **正面 USB-C**、沒經 Hub（代理由系統資訊推斷：非 Thunderbolt 匯流排、480 Mb/s、供電 12 W；不對再更正） 2) 告訴代理：Wi-Fi 目前是 2.4 還是 5 GHz、能否切換頻段（AP 已查到是 ASUS RT-AC86U，雙頻） 3) 先讓 iPhone 電量降到 80% 以下，再接回 Mac；亮度手動調到 50%，關閉自動亮度（設定 → 輔助使用 → 顯示與文字大小） |
| 預估分鐘數 | 5（等電量下降另計） |
| 為什麼要回家 | 要看實體接線、拿手機調亮度 |
| 做完後代理會接著做 | T-22 走 USB 路徑（T-21 已驗證可用）投射 720p30 30 分鐘、每分鐘記錄電量／充電狀態／thermalState；能切頻段的話跑 T-23 另一頻段 10 分鐘；結果寫入 `docs/m0-results.md` |
| 相關指令／路徑 | `docs/m0-results.md` T-22、T-23 |

### H-14 ✅ T-20 補測：關閉 iPhone Wi-Fi 後 USB 投射（2026-10-28 17:43 完成：Wi-Fi 關閉可運作，28.4 fps、83.5 ms；Wi-Fi 可以開回來）

| 欄位 | 內容 |
|---|---|
| 背景 | T-20 目前用手機的 Wi-Fi IP 當 ICE-TCP candidate。如果只插 USB、不連 Wi-Fi，可能沒有這個 IP，USB 模式最主要的使用情境就無法成立 |
| 動作 | XS Max 接著 USB 並解鎖 → 控制中心關閉 Wi-Fi（**飛航模式不要開**）→ 告訴代理 |
| 預估分鐘數 | 3 |
| 做完後代理會接著做 | 跑 T-20 USB 路徑 60 秒 720p30。能播：帳本 T-20 補一筆「Wi-Fi 關閉可運作」。不能播：記錄錯誤訊息，評估改宣告其他介面 IP（例如 USB 網路介面或 `169.254.x.x`）或改走 T-20 備援方案（WebSocket 加原生 VideoToolbox），時間盒 2 小時，結果寫進日誌與帳本（T-20 加附註，不改編號） |
| 注意 | 代理已先準備好（2026-10-28 16:40）：信令也改走 USB，candidate 改宣告手機 USB 介面的 `169.254.x.x` 位址；Wi-Fi 開著時實測通過（28.4 fps、83 ms）。你只要關 Wi-Fi，代理跑 `scripts/44-ios-usb-session.sh str0m pattern-720p30 30 60`。iPhone 上要裝著代理今天建的 Debug 版 App（目前已裝好，不要刪） |
| 相關指令／路徑 | `logs/T-20/`、`docs/m0-results.md` T-20 |

### H-17 ✅ T-14 完整鏈實測：Mac 視窗即時投射到 iPhone（順便做 T-18 靜止畫面；2026-10-29 完成：T-14 119 ms／27.5 fps、T-18 靜止 0 fps）

| 欄位 | 內容 |
|---|---|
| 背景 | 代理 10-29 已把 Mac 擷取接到 WebRTC 送端，模擬器自測通過（延遲 57 ms、27.9 fps）。實機要有人在 Picker 點選視窗，macOS 規定這一步不能由程式代勞 |
| 動作 | 1) iPhone 接 USB、**解鎖**、連家裡 Wi-Fi，亮度維持 50% 2) 告訴代理「T-14 可以開始」 3) 代理啟動後，Mac 螢幕左上會出現一個灰底、上方有黑白條碼的大畫面，右邊有一個「With Mi P0 Capture」小視窗 4) 按小視窗的「選擇要擷取的視窗」→ 在跳出的選擇器點**「With Mi 條碼測試畫面」**（清單裡沒有就告訴代理）→ 跑 10 分鐘，期間不要移動、縮小那個條碼畫面（被別的視窗蓋住沒關係） 5) 代理接著跑第二輪：同樣按按鈕，這次選 **Safari 正在播 YouTube 的視窗**，10 分鐘（量真實內容的 fps） 6) 第三輪 T-18：選一個**不會動的視窗**（例如「備忘錄」的一篇筆記），5 分鐘不要碰它 |
| 預估分鐘數 | 約 30（大多是等待，只有每輪開頭要點兩下） |
| 做完後代理會接著做 | 第一輪寫帳本 T-14（fps、延遲、掉幀），第二輪補真實內容 fps，第三輪寫 T-18（靜止時每秒送幾幀、位元率） |
| 注意 | 走 Wi-Fi 對照 T-06／T-09；要不要再跑一輪 USB 版由代理視結果提議。條碼畫面是 1280×720，佔螢幕左上大半，量測期間不要關掉 |

### H-18 ⏸️ Android 實機：接上 Mac 並允許 USB 偵錯（D-22：M1 先以模擬器判定，找到 Android 手機再做，不擋後續工作）

| 欄位 | 內容 |
|---|---|
| 背景 | 代理 10-29 做好 Android App（`apps/android`，分支 `feature/p1-android`），在 Android 16 模擬器上配對、Agent 重啟 20 次、Wi-Fi 斷線重連 20 次都通過。M1 門檻要一台 Android 實機（PD-13：Wei 需另備 Android 測試環境） |
| 動作 | 1) 準備一支 Android 手機（Android 7 以上；越舊越能代表目標族群），連家裡同一個 Wi-Fi 2) 開發人員選項：設定 →「關於手機」→ 連點「版本號碼」7 次 3) 設定 → 系統 →「開發人員選項」→ 開啟「USB 偵錯」 4) 用 USB 線接 Mac mini，手機跳出「允許 USB 偵錯嗎？」→ 勾「一律允許這部電腦」→ 允許 5) 告訴代理手機型號與 Android 版本 |
| 預估分鐘數 | 5（之後代理自動跑約 20 分鐘，期間手機放著、螢幕保持亮著） |
| 做完後代理會接著做 | 用 adb 安裝 App 並直接配對（`scripts/p1/android-pair.sh`）→ Agent 重啟 20 次 → `adb svc wifi` 斷線重連 20 次（D-19 的門檻判定）→ 寫 m1-report。最後請 Wei 用手機相機掃一次 QR，確認掃描畫面能用 |
| 注意 | 有些手機（小米、華為等）安裝 App 還要在手機上另外按「允許透過 USB 安裝」，代理會在聊天裡提醒。手機若有行動數據，測試期間代理會用 adb 暫時關閉，結束後打開 |
| 相關指令／路徑 | `scripts/p1/android-pair.sh`、`scripts/p1/agent-restart-test.sh`、`scripts/p1/wifi-reconnect-test.sh <次數> <data> <port> adb` |

### H-16 ⬜ T-23 補 2.4 GHz 對照（不急）

| 欄位 | 內容 |
|---|---|
| 背景 | T-23 要比較 2.4 與 5 GHz。目前所有 Wi-Fi 結果都是 5 GHz（Wei 10-28 確認），還缺 2.4 GHz 一輪 |
| 動作 | 讓 iPhone 連到 RT-AC86U 的 2.4 GHz 網路（路由器若 2.4／5 GHz 用不同名稱，在設定 → Wi-Fi 選 2.4 GHz 那個；若同名，要在路由器管理頁暫時分開或關掉 5 GHz）→ 告訴代理 |
| 預估分鐘數 | 5（另加代理量測 10 分鐘） |
| 做完後代理會接著做 | 跑 Wi-Fi 720p30 10 分鐘，記錄 fps、延遲、抖動，與 5 GHz 對照寫進帳本 T-23 |
| 注意 | 只是資訊收集，不影響 M0 Go/No-Go |

### H-12 ✅ 填入 CI 簽章 secrets（M1 門檻「CI」；2026-10-29 22:23 完成，5 個 secret 都已設定、.p12 已刪）

| 欄位 | 內容 |
|---|---|
| 動作 | 1) 鑰匙圈存取 → 「我的憑證」→ 右鍵「Apple Development: <Apple ID>」→ 輸出成 .p12（設一組密碼） 2) 終端機執行（`<…>` 換成實際值）：<br>`base64 -i <檔案>.p12 \| gh secret set APPLE_CERTIFICATE -R djayeazy/with-mi`<br>`gh secret set APPLE_CERTIFICATE_PASSWORD -R djayeazy/with-mi`（貼密碼）<br>`gh secret set APPLE_SIGNING_IDENTITY -R djayeazy/with-mi -b "Apple Development: <Apple ID> (<憑證 ID>)"`<br>`gh secret set TAURI_SIGNING_PRIVATE_KEY -R djayeazy/with-mi < ~/.tauri/withmi-updater.key`<br>（`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：金鑰沒有密碼時不必設；原本寫的 `-b ""` 會讓 gh 停下來要求輸入，GitHub 也不收空值） |
| 預估分鐘數 | 5 |
| 為什麼要回家 | 技術上遠端可做，但涉及憑證匯出與密碼，建議在本機操作 |
| 做完後代理會接著做 | 推測試 tag，確認 release.yml 產出已簽章的 macOS dmg 與 Windows 安裝檔 |
| 注意 | 代理不代為處理憑證與密碼。Developer ID 取得前只能用 Apple Development 簽章，無法公證 |

### 其他（不急）

- 處理桌面舊資料夾 `~/Desktop/withmi-p0`：封存 `mv ~/Desktop/withmi-p0 ~/code/withmi-p0-archive` 或刪除；之後改在 `~/code/with_mi` 開新對話。

---

## 代理明天的工作（2026-10-30）

開工前先補 10-29 23:46 日報之後的變化（agent-rules §10）。

| 編號 | 內容 | 產出 |
|---|---|---|
| A-1 ✅ | M1 收尾：m1-report 正式版（Android 依 D-22 用模擬器、CI 標「macOS 通過、Windows 待憑證」），問 Wei 是否合併 `feature/p1-android`、開 M1 PR | m1-report |
| A-2 ✅ | M0 收尾：m0-report 改正式版，PR #1 從草稿改成可審查（不合併） | m0-report、PR #1 |
| B-1 | Android 程式自我審查（邊界情況、資源釋放、執行緒） | commit、CI |
| B-2 | 查證 Android 17 本機網路權限，寫進 m1-report §3（不改 targetSdk） | m1-report §3 |
| B-3 | 簽章檢查腳本：dmg 的 codesign、Windows Authenticode 一次輸出 | `scripts/p1/` |
| C-1 ✅ | 清 Xcode 檔案（Wei 自己處理） | — |

已完成（10-29）：T-14／T-18 分析與帳本、CI 簽章驗證（原 A-1、A-2）；Android 依 D-22 用模擬器（原 A-3）。

## 已完成

| 編號 | 內容 | 完成日 |
|---|---|---|
| P-1～P-5 | 10-28 代理工作：不簽章試跑、自我審查 5 項、H-11 準備腳本、Wi-Fi 重連量測、Agent 建置 | 2026-10-28 |
| H-09 | 清出磁碟空間並安裝 iOS 17 模擬器（可用空間回到 27 GB） | 2026-10-28 |
| H-01 | Xcode 授權 | 2026-10-27 |
| H-02 | GitHub 推送 | 2026-10-27 |
| H-03 | iPhone 接上並信任這台 Mac | 2026-10-27 |
| H-04 | iPhone 開發者模式 | 2026-10-27 |
| H-06 | 信任開發者憑證 | 2026-10-27 |
| H-07 | 允許本機網路權限（M0 測試 App） | 2026-10-27 |
| H-08 | Xcode 登入 Apple ID | 2026-10-27 |

## 已延後（deferred，不需要處理）

| 項目 | 原因 |
|---|---|
| 0.2 Windows 擷取 | iPhone 版咒語範圍調整 |
| 0.4 Android 量測 | 同上；程式碼保留在 `spikes/android-shell/` |
| 0.5 公證 | 無 Developer ID；`ci/notarize.sh` exit=10，待 Developer ID 重測 |

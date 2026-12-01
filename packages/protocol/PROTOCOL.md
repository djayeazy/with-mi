# With Mi 訊息協定（schema 版本 1）

權威定義：`src/lib.rs`。跨語言範例：`fixtures/*.json`（Rust、Swift、JS 的測試都讀同一組檔案）。

## 傳輸

- WebSocket，路徑 `/ws`，每則訊息是一個 JSON 文字訊息，以 `type` 區分（snake_case）。
- 手機端由原生層連線（D-09），網頁透過橋接收發。

## 交握

| 步驟 | 方向 | 訊息 | 說明 |
|---|---|---|---|
| 配對 | 手機 → Agent | `pair_request`（`secret` 來自 QR） | 10 秒內必須是第一則訊息 |
| | Agent → 手機 | `pair_ok`（`token`） 後關閉 | token 只出現這一次，手機存 Keychain／Keystore |
| 連線 | 手機 → Agent | `hello`（`token`、`protocol: {min,max}`、`caps`） | |
| | Agent → 手機 | `hello_ack`（`protocol`、`session_id`、`heartbeat_ms`） | |
| 心跳 | 手機 → Agent | `ping {t}` | 間隔 `heartbeat_ms`；Agent 超過 3 個間隔沒收到任何訊息就斷線 |
| | Agent → 手機 | `pong {t, peer_t}` | `peer_t` 供時鐘校正 |

版本協商：取雙方區間交集的最大值；沒有交集回 `error`（`unsupported_version`，附 `supported`）並關閉。

## 錯誤碼

| code | 手機端處理 |
|---|---|
| `bad_request` | 程式錯誤，記 log |
| `unsupported_version` | 提示更新 App 或 Agent，不重試 |
| `unauthorized` | 清除 token，回到配對畫面，不重試 |
| `pairing_rejected` | 提示重新掃 QR |
| `internal` | 依重連策略重試 |

## 配對密鑰與 token

- 密鑰 10 字元（排除易混淆字元），一次只有一組有效，120 秒失效，用過即作廢；猜錯不會讓正確密鑰失效。
- token 32 bytes 隨機值（base64url，43 字元）；Agent 只存 SHA-256；同一 `device_id` 重新配對會讓舊 token 失效。

## 畫面資料（M2）

手機在 `hello.caps` 帶 `ui` 才會收到；舊版 App 不帶就不送，所以不必升協定版本。

| 方向 | 訊息 | 說明 |
|---|---|---|
| Agent → 手機 | `ui {data}` | 原生層不解讀，原樣交給網頁 `WithMi.onMessage(data)`；連線建立後先送一份完整快照（layout、scene、各 widget 最新值），之後有變化才送 |
| 手機 → Agent | `widget_action {widget, action, args?}` | 媒體：`{"widget":"media","action":"toggle"}`，action 為 `toggle`／`prev`／`next`<br>換 Widget（長按卡片）：`{"widget":"layout","action":"set_slot","args":{"scene":"work","slot":2,"widget":"stocks"}}`，Agent 存檔後送新的 `layout` 給所有手機 |

`ui.data` 的種類（`data.type`）：

| type | 欄位 | 說明 |
|---|---|---|
| `layout` | `layout: {scenes: [{id, name, slots: [大, 小, 小]}]}` | 版面在電腦端設定，手機長按卡片也可換單一格 |
| `scene` | `active`（場景 id）、`reason`（顯示在場景名稱旁） | 電腦端自動切換場景；手機左右滑是暫時手動覆寫 10 分鐘 |
| `widget_data` | `widget`、`data` | Widget id：`clock`、`weather`、`sysmon`、`media`、`calendar`、`stocks`、`photos`、`cast`；`data` 欄位見 `packages/web/app.js` 各 Widget 的 `render` |

原生層會快取最近一份 `layout`、`scene` 與每個 widget 的 `widget_data`，網頁重新載入（例如 Android renderer 被系統回收）後重播，layout 先送。

## 視窗投射（M3）

手機在 `hello.caps` 帶 `cast`、Agent 的 `hello_ack.caps` 也帶 `cast` 才會用。信令走這條連線（D-09），媒體走 WebRTC 自己的 UDP。原生層不解讀 `cast.data`，兩個方向都原樣轉送；網頁收到的是 `WithMi.onMessage({type:"cast", data})`，送出用 `post({type:"cast", data})`。

| 方向 | `data.type` | 欄位 | 說明 |
|---|---|---|---|
| 手機 → Agent | `start` | — | 打開投射畫面（卡片或全螢幕）時送；Agent 為這條連線建立 WebRTC，回 `offer` |
| Agent → 手機 | `offer` | `sdp` | Agent 是 ice-lite，只送 host candidate（已寫在 SDP 裡） |
| 手機 → Agent | `answer` | `sdp` | |
| 手機 → Agent | `candidate` | `candidate`（`candidate:...` 字串） | 可省略；Agent 是 ice-lite，靠手機主動檢查 |
| 手機 → Agent | `stop` | — | 離開投射畫面時送；連線斷掉也會自動停止 |
| Agent → 手機 | `state` | `state`：`idle`（沒有選視窗）、`connecting`、`live`、`error`；`window`、`fmt`、`error`（可選） | 顯示在投射卡片上 |

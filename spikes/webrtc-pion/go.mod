module github.com/withmi/p0/pion-sender

go 1.22

// 0.3 — Pion sidecar 版最小 WebRTC 發送端。
//
// 與 str0m 版的對照條件（為了讓 2 小時 RSS 數據可比）：
//   - 同一份 H.264 素材（spikes/testsrc 產出）
//   - 同一台信令伺服器（spikes/signaling/server.js）
//   - 同一個接收端（headless Chrome 載入 spikes/shared-web）
//   - 同樣 30 fps 定速推流、同樣的送出時刻 CSV 格式
//
// 版本固定在 v3：v4 的 API 有變動（SettingEngine、TrackLocal 介面）。
require (
	github.com/gorilla/websocket v1.5.1
	github.com/pion/webrtc/v3 v3.2.24
)

require (
	github.com/davecgh/go-spew v1.1.1 // indirect
	github.com/google/uuid v1.3.1 // indirect
	github.com/pion/datachannel v1.5.5 // indirect
	github.com/pion/dtls/v2 v2.2.7 // indirect
	github.com/pion/ice/v2 v2.3.11 // indirect
	github.com/pion/interceptor v0.1.25 // indirect
	github.com/pion/logging v0.2.2 // indirect
	github.com/pion/mdns v0.0.8 // indirect
	github.com/pion/randutil v0.1.0 // indirect
	github.com/pion/rtcp v1.2.12 // indirect
	github.com/pion/rtp v1.8.3 // indirect
	github.com/pion/sctp v1.8.8 // indirect
	github.com/pion/sdp/v3 v3.0.6 // indirect
	github.com/pion/srtp/v2 v2.0.18 // indirect
	github.com/pion/stun v0.6.1 // indirect
	github.com/pion/transport/v2 v2.2.3 // indirect
	github.com/pion/turn/v2 v2.1.3 // indirect
	github.com/pmezard/go-difflib v1.0.0 // indirect
	github.com/stretchr/testify v1.8.4 // indirect
	golang.org/x/crypto v0.14.0 // indirect
	golang.org/x/net v0.17.0 // indirect
	golang.org/x/sys v0.13.0 // indirect
	gopkg.in/yaml.v3 v3.0.1 // indirect
)

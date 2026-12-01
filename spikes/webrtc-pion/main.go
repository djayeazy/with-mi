// pion-sender — With Mi P0 / 0.3 Pion sidecar 版最小 WebRTC 發送端
//
// 與 str0m 版做同一件事、用同一套信令與同一份素材，
// 唯一的差別就是 WebRTC 堆疊 —— 這樣 2 小時 RSS 走勢才能直接比較。
//
// 用法：
//
//	pion-sender -h264 artifacts/pattern-720p30.h264 \
//	            -ws ws://127.0.0.1:8080/ws \
//	            -send-log logs/send-pion-001.csv \
//	            [-loop] [-duration-secs 7200]
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"log"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/gorilla/websocket"
	"github.com/pion/webrtc/v3"
	"github.com/pion/webrtc/v3/pkg/media"
)

// 由 -fps 設定（預設 30）；素材的幀率必須相同，否則條碼幀序號與送出時刻對不上
var (
	fps      = 30
	frameDur = time.Second / 30
)

type sigMsg struct {
	Type             string          `json:"type"`
	SDP              string          `json:"sdp,omitempty"`
	Candidate        string          `json:"candidate,omitempty"`
	SDPMid           string          `json:"sdpMid,omitempty"`
	SDPMLineIndex    *uint16         `json:"sdpMLineIndex,omitempty"`
	Role             string          `json:"role,omitempty"`
	RunID            string          `json:"runid,omitempty"`
	Text             string          `json:"text,omitempty"`
	Stack            string          `json:"stack,omitempty"`
	Frames           [][2]uint64     `json:"frames,omitempty"`
	UA               json.RawMessage `json:"ua,omitempty"`
}

// signaller 把 WebSocket 包成「一個讀 channel + 一個執行緒安全的 send」，
// 讓主流程完全不必處理網路錯誤時序。
type signaller struct {
	conn *websocket.Conn
	mu   sync.Mutex
	In   chan sigMsg
}

func dialSignal(url string) (*signaller, error) {
	c, _, err := websocket.DefaultDialer.Dial(url, nil)
	if err != nil {
		return nil, fmt.Errorf("WebSocket 連線失敗 %s: %w", url, err)
	}
	s := &signaller{conn: c, In: make(chan sigMsg, 64)}
	go func() {
		defer close(s.In)
		for {
			var m sigMsg
			if err := c.ReadJSON(&m); err != nil {
				log.Printf("[signal] 讀取結束: %v", err)
				return
			}
			s.In <- m
		}
	}()
	return s, nil
}

func (s *signaller) send(v any) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if err := s.conn.WriteJSON(v); err != nil {
		log.Printf("[signal] 送出失敗: %v", err)
	}
}

func nowMs() uint64 { return uint64(time.Now().UnixMilli()) }

func main() {
	h264Path := flag.String("h264", "", "H.264 Annex-B 素材路徑（必填）")
	wsURL := flag.String("ws", "ws://127.0.0.1:8080/ws", "信令 WebSocket URL")
	sendLog := flag.String("send-log", "logs/send-pion.csv", "每幀送出時刻的 CSV 輸出路徑")
	loopForever := flag.Bool("loop", false, "素材播完後循環（2 小時測試用）")
	durationSecs := flag.Int("duration-secs", 0, "跑滿這麼多秒就結束（0 = 不限）")
	flag.IntVar(&fps, "fps", 30, "送出幀率，需與素材一致（30 或 15）")
	flag.Parse()
	frameDur = time.Second / time.Duration(fps)

	log.SetFlags(log.LstdFlags | log.Lmicroseconds)

	if *h264Path == "" {
		log.Fatal("必須指定 -h264")
	}

	// ---------- 1) 讀素材並切幀 ----------
	log.Printf("[main] 讀取 %s", *h264Path)
	raw, err := os.ReadFile(*h264Path)
	if err != nil {
		log.Fatalf("讀不到 %s: %v", *h264Path, err)
	}
	splitter := NewAnnexBSplitter()
	units, err := splitter.SplitAll(raw)
	if err != nil {
		log.Fatalf("切幀失敗: %v", err)
	}
	raw = nil // 讓 GC 回收原始檔，RSS 基線才乾淨
	log.Printf("[main] 切出 %d 個存取單元（%.1f 秒 @%d fps），參數集=%v",
		len(units), float64(len(units))/float64(fps), fps, splitter.HaveParameterSets())

	// ---------- 2) 送出時刻 CSV ----------
	if err := os.MkdirAll(filepath.Dir(*sendLog), 0o755); err != nil {
		log.Fatalf("建立 log 目錄失敗: %v", err)
	}
	csv, err := os.Create(*sendLog)
	if err != nil {
		log.Fatalf("無法建立 %s: %v", *sendLog, err)
	}
	defer csv.Close()
	fmt.Fprintln(csv, "frame_idx,send_epoch_ms,is_keyframe,bytes")

	// ---------- 3) 信令 ----------
	sig, err := dialSignal(*wsURL)
	if err != nil {
		log.Fatal(err)
	}
	ua, _ := json.Marshal(map[string]any{
		"stack": "pion", "fps": fps, "frames": len(units), "h264": *h264Path,
	})
	sig.send(sigMsg{Type: "hello", Role: "sender", UA: ua})

	log.Print("[main] 等待接收端就緒…")
	waitDeadline := time.After(5 * time.Minute)
waitLoop:
	for {
		select {
		case m, ok := <-sig.In:
			if !ok {
				log.Fatal("信令連線在協商前就關閉")
			}
			switch m.Type {
			case "peer-ready":
				log.Print("[main] 接收端就緒")
				break waitLoop
			case "hello-ack":
				log.Printf("[main] hello-ack runid=%s", m.RunID)
			default:
				log.Printf("[main] 協商前收到 %s，先忽略", m.Type)
			}
		case <-waitDeadline:
			log.Fatal("等待接收端超過 5 分鐘，放棄")
		}
	}

	// ---------- 4) PeerConnection ----------
	// 區網內不需要 STUN/TURN；留空可省掉一次外網往返，也讓 ICE 更快收斂。
	pc, err := webrtc.NewPeerConnection(webrtc.Configuration{ICEServers: nil})
	if err != nil {
		log.Fatalf("建立 PeerConnection 失敗: %v", err)
	}
	defer pc.Close()

	track, err := webrtc.NewTrackLocalStaticSample(
		webrtc.RTPCodecCapability{MimeType: webrtc.MimeTypeH264},
		"video", "withmi-p0",
	)
	if err != nil {
		log.Fatalf("建立 track 失敗: %v", err)
	}
	rtpSender, err := pc.AddTrack(track)
	if err != nil {
		log.Fatalf("AddTrack 失敗: %v", err)
	}

	// 必須持續讀 RTCP，否則 Pion 內部的 interceptor buffer 會一直成長
	// —— 這正好是 2 小時 RSS 測試最容易誤判的坑，所以明確處理。
	go func() {
		buf := make([]byte, 1500)
		for {
			if _, _, err := rtpSender.Read(buf); err != nil {
				return
			}
		}
	}()

	mediaReady := make(chan struct{})
	var once sync.Once
	pc.OnICEConnectionStateChange(func(s webrtc.ICEConnectionState) {
		log.Printf("[main] ICE 狀態 %s", s)
		sig.send(sigMsg{Type: "note", Text: "pion ice=" + s.String()})
	})
	pc.OnConnectionStateChange(func(s webrtc.PeerConnectionState) {
		log.Printf("[main] 連線狀態 %s", s)
		sig.send(sigMsg{Type: "note", Text: "pion conn=" + s.String()})
		if s == webrtc.PeerConnectionStateConnected {
			once.Do(func() { close(mediaReady) })
		}
	})
	pc.OnICECandidate(func(c *webrtc.ICECandidate) {
		if c == nil {
			return
		}
		ci := c.ToJSON()
		sig.send(sigMsg{Type: "candidate", Candidate: ci.Candidate,
			SDPMid: derefStr(ci.SDPMid), SDPMLineIndex: ci.SDPMLineIndex})
	})

	offer, err := pc.CreateOffer(nil)
	if err != nil {
		log.Fatalf("CreateOffer 失敗: %v", err)
	}
	if err := pc.SetLocalDescription(offer); err != nil {
		log.Fatalf("SetLocalDescription 失敗: %v", err)
	}
	sig.send(sigMsg{Type: "offer", SDP: offer.SDP})
	log.Print("[main] 已送出 offer")

	// 信令處理（背景）
	go func() {
		for m := range sig.In {
			switch m.Type {
			case "answer":
				if err := pc.SetRemoteDescription(webrtc.SessionDescription{
					Type: webrtc.SDPTypeAnswer, SDP: m.SDP,
				}); err != nil {
					log.Printf("[main] SetRemoteDescription 失敗: %v", err)
				} else {
					log.Print("[main] 已接受 answer")
				}
			case "candidate":
				if err := pc.AddICECandidate(webrtc.ICECandidateInit{
					Candidate: m.Candidate, SDPMid: &m.SDPMid, SDPMLineIndex: m.SDPMLineIndex,
				}); err != nil {
					log.Printf("[main] AddICECandidate 失敗: %v", err)
				}
			}
		}
	}()

	// ---------- 5) 推流 ----------
	select {
	case <-mediaReady:
		log.Print("[main] 媒體就緒，開始推流")
	case <-time.After(2 * time.Minute):
		log.Fatal("等待連線建立超過 2 分鐘，放棄")
	}

	start := time.Now()
	var deadline <-chan time.Time
	if *durationSecs > 0 {
		deadline = time.After(time.Duration(*durationSecs) * time.Second)
	}

	ticker := time.NewTicker(frameDur)
	defer ticker.Stop()
	statTicker := time.NewTicker(30 * time.Second)
	defer statTicker.Stop()

	cursor := 0
	var framesSent uint64
	batch := make([][2]uint64, 0, 64)

	for {
		select {
		case <-deadline:
			log.Printf("[main] 達到 -duration-secs %d，結束", *durationSecs)
			goto done

		case <-statTicker.C:
			csv.Sync()
			log.Printf("[main] STATS t=%.0fs frames_sent=%d cursor=%d/%d",
				time.Since(start).Seconds(), framesSent, cursor, len(units))

		case <-ticker.C:
			if cursor >= len(units) {
				if !*loopForever {
					log.Printf("[main] 素材播完，結束（共 %d 幀）", framesSent)
					goto done
				}
				cursor = 0
				log.Printf("[main] 素材播完，循環（已送 %d 幀）", framesSent)
			}
			au := units[cursor]
			sendMs := nowMs()
			if err := track.WriteSample(media.Sample{Data: au.Data, Duration: frameDur}); err != nil {
				log.Printf("[main] WriteSample 失敗: %v", err)
			} else {
				kf := 0
				if au.IsKeyframe {
					kf = 1
				}
				// 條碼裡燒的是素材內的幀序號，所以記 cursor
				fmt.Fprintf(csv, "%d,%d,%d,%d\n", cursor, sendMs, kf, len(au.Data))
				batch = append(batch, [2]uint64{uint64(cursor), sendMs})
				framesSent++
			}
			cursor++

			if len(batch) >= 60 {
				sig.send(sigMsg{Type: "sent-frames", Stack: "pion", Frames: batch})
				batch = batch[:0]
			}
		}
	}

done:
	if len(batch) > 0 {
		sig.send(sigMsg{Type: "sent-frames", Stack: "pion", Frames: batch})
	}
	sig.send(sigMsg{Type: "note", Text: fmt.Sprintf("pion sender 結束 frames_sent=%d", framesSent)})
	csv.Sync()
	time.Sleep(500 * time.Millisecond) // 讓最後的信令訊息寫出去
	log.Printf("[main] 結束，共送 %d 幀，送出時刻記在 %s", framesSent, *sendLog)
}

func derefStr(p *string) string {
	if p == nil {
		return ""
	}
	return *p
}

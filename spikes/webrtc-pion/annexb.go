package main

// H.264 Annex-B 存取單元切分器 —— 與 spikes/webrtc-str0m/src/h264.rs 邏輯完全一致。
//
// 兩版刻意用同一套切幀規則，這樣 2 小時 RSS 測試中「餵給堆疊的東西」
// 是逐位元組相同的，差異才能歸因到 WebRTC 堆疊本身。
//
// 切幀判定：遇到 VCL NAL（type 1..5）且 first_mb_in_slice == 0
// （＝ NAL header 後第一個 byte 最高位元為 1），且本存取單元已有 VCL NAL → 新幀開頭。
//
// SPS(7)/PPS(8) 會被快取，並在每個 IDR(5) 前補一份（若該 AU 自己沒帶）。

import (
	"bytes"
	"errors"
)

type AccessUnit struct {
	Data       []byte // Annex-B（含 4-byte start code）
	IsKeyframe bool
}

type AnnexBSplitter struct {
	sps []byte
	pps []byte
}

func NewAnnexBSplitter() *AnnexBSplitter { return &AnnexBSplitter{} }

// findStartCode 回傳 buf[from:] 中下一個 start code 的 (位置, 長度)。
// 找不到時回傳 (-1, 0)。
func findStartCode(buf []byte, from int) (int, int) {
	for i := from; i+3 <= len(buf); i++ {
		if buf[i] == 0 && buf[i+1] == 0 {
			if buf[i+2] == 1 {
				return i, 3
			}
			if i+4 <= len(buf) && buf[i+2] == 0 && buf[i+3] == 1 {
				return i, 4
			}
		}
	}
	return -1, 0
}

func (s *AnnexBSplitter) HaveParameterSets() bool {
	return s.sps != nil && s.pps != nil
}

// SplitAll 把整個 elementary stream 切成存取單元。
//
// 一次全讀進記憶體是刻意的：2 小時測試要量的是 WebRTC 堆疊的 RSS 成長，
// 素材本身佔用的記憶體必須是固定常數，否則「邊讀檔邊 buffer」會混進數據。
// 實際產品不會這樣做。
func (s *AnnexBSplitter) SplitAll(stream []byte) ([]AccessUnit, error) {
	pos, n := findStartCode(stream, 0)
	if pos < 0 {
		return nil, errors.New("找不到任何 Annex-B start code，輸入不是 H.264 elementary stream")
	}

	// 先掃出所有 NAL 的範圍
	type span struct{ start, end int }
	var nals []span
	cur := pos + n
	for {
		p, l := findStartCode(stream, cur)
		if p < 0 {
			nals = append(nals, span{cur, len(stream)})
			break
		}
		nals = append(nals, span{cur, p})
		cur = p + l
	}

	var units []AccessUnit
	var au []byte
	auHasVCL := false
	auIsIDR := false

	for _, sp := range nals {
		if sp.start >= sp.end {
			continue
		}
		nal := stream[sp.start:sp.end]
		nalType := nal[0] & 0x1f

		switch nalType {
		case 7:
			s.sps = append([]byte(nil), nal...)
		case 8:
			s.pps = append([]byte(nil), nal...)
		}

		isVCL := nalType >= 1 && nalType <= 5
		// H.264 7.4.1.2.3：VCL 之後出現 SEI/SPS/PPS/AUD（6–9）或 14–18 代表下一個 AU 開始；
		// 漏判會把 IDR 前的參數集與 SEI 黏在前一個 P 幀，iOS WebKit 解碼失敗（見 str0m 版 h264.rs）
		startsNewFrame := auHasVCL && ((nalType >= 6 && nalType <= 9) || (nalType >= 14 && nalType <= 18) ||
			(isVCL && len(nal) >= 2 && (nal[1]&0x80) != 0))

		if startsNewFrame {
			units = append(units, s.finishAU(au, auIsIDR))
			au = nil
			auHasVCL = false
			auIsIDR = false
		}

		au = append(au, 0, 0, 0, 1)
		au = append(au, nal...)

		if isVCL {
			auHasVCL = true
			if nalType == 5 {
				auIsIDR = true
			}
		}
	}

	if auHasVCL {
		units = append(units, s.finishAU(au, auIsIDR))
	}
	if len(units) == 0 {
		return nil, errors.New("切不出任何存取單元（檔案裡沒有 VCL NAL）")
	}
	return units, nil
}

func (s *AnnexBSplitter) finishAU(au []byte, isIDR bool) AccessUnit {
	if !isIDR {
		return AccessUnit{Data: au, IsKeyframe: false}
	}
	out := make([]byte, 0, len(au)+64)
	for _, ps := range [][]byte{s.sps, s.pps} {
		if ps == nil {
			continue
		}
		if bytes.Contains(au, ps) {
			continue // 該 AU 自己已經帶了，不重複插入
		}
		out = append(out, 0, 0, 0, 1)
		out = append(out, ps...)
	}
	out = append(out, au...)
	return AccessUnit{Data: out, IsKeyframe: true}
}

package main

import (
	"bytes"
	"testing"
)

// buildStream 組一個最小 Annex-B 串流：SPS, PPS, IDR, P, P
// 與 str0m 版 h264.rs 的測試用同一組位元組，兩邊切幀結果必須一致。
func buildStream() []byte {
	var v []byte
	push := func(nal []byte) {
		v = append(v, 0, 0, 0, 1)
		v = append(v, nal...)
	}
	push([]byte{0x67, 0x42, 0x00, 0x0a}) // SPS
	push([]byte{0x68, 0xce, 0x3c, 0x80}) // PPS
	push([]byte{0x65, 0x88, 0x84, 0x00}) // IDR, first_mb=0
	push([]byte{0x41, 0x9a, 0x00, 0x00}) // P,   first_mb=0
	push([]byte{0x41, 0x9e, 0x11, 0x22}) // P,   first_mb=0
	return v
}

func TestSplitThreeFrames(t *testing.T) {
	s := NewAnnexBSplitter()
	units, err := s.SplitAll(buildStream())
	if err != nil {
		t.Fatalf("SplitAll 失敗: %v", err)
	}
	if len(units) != 3 {
		t.Fatalf("應切出 3 幀（IDR + 2×P），實際 %d", len(units))
	}
	if !units[0].IsKeyframe {
		t.Error("第 1 幀應為關鍵幀")
	}
	if units[1].IsKeyframe || units[2].IsKeyframe {
		t.Error("第 2、3 幀不應為關鍵幀")
	}
	if !s.HaveParameterSets() {
		t.Error("應已快取 SPS 與 PPS")
	}
}

func TestParameterSetsNotDuplicated(t *testing.T) {
	s := NewAnnexBSplitter()
	units, _ := s.SplitAll(buildStream())
	sps := []byte{0x67, 0x42, 0x00, 0x0a}
	if n := bytes.Count(units[0].Data, sps); n != 1 {
		t.Errorf("SPS 應只出現 1 次，實際 %d 次", n)
	}
}

func TestThreeByteStartCode(t *testing.T) {
	var v []byte
	v = append(v, 0, 0, 1, 0x65, 0x88, 0x00)
	v = append(v, 0, 0, 1, 0x41, 0x9a, 0x00)
	s := NewAnnexBSplitter()
	units, err := s.SplitAll(v)
	if err != nil {
		t.Fatalf("SplitAll 失敗: %v", err)
	}
	if len(units) != 2 {
		t.Errorf("3-byte start code 也應切出 2 幀，實際 %d", len(units))
	}
}

func TestNonH264ReturnsError(t *testing.T) {
	s := NewAnnexBSplitter()
	if _, err := s.SplitAll([]byte("this is not h264 at all")); err == nil {
		t.Error("非 H.264 輸入應回報錯誤而不是 panic")
	}
}

// 關鍵幀必須在 IDR 前面補上參數集 —— 接收端中途加入時全靠這個。
func TestIDRGetsParameterSetsWhenMissing(t *testing.T) {
	s := NewAnnexBSplitter()
	// 先餵一段含 SPS/PPS 的，讓 splitter 快取起來
	s.SplitAll(buildStream())

	// 再餵一段只有 IDR、沒帶參數集的
	var v []byte
	v = append(v, 0, 0, 0, 1, 0x65, 0x88, 0x77, 0x66)
	units, err := s.SplitAll(v)
	if err != nil {
		t.Fatalf("SplitAll 失敗: %v", err)
	}
	if !bytes.Contains(units[0].Data, []byte{0x67, 0x42, 0x00, 0x0a}) {
		t.Error("IDR 幀前面應補上快取的 SPS")
	}
	if !bytes.Contains(units[0].Data, []byte{0x68, 0xce, 0x3c, 0x80}) {
		t.Error("IDR 幀前面應補上快取的 PPS")
	}
}

// 與 str0m 版「第二個_idr_前的參數集與_sei_不黏在前一幀」同一組位元組
func TestParamSetsAndSEIBeforeSecondIDRStartNewAU(t *testing.T) {
	v := buildStream()
	for _, nal := range [][]byte{
		{0x67, 0x42, 0x00, 0x0a},       // SPS
		{0x68, 0xce, 0x3c, 0x80},       // PPS
		{0x06, 0x05, 0x01, 0xff, 0x80}, // SEI（VideoToolbox 每個 IDR 前都會插）
		{0x65, 0x88, 0x84, 0x00},       // IDR
	} {
		v = append(v, 0, 0, 0, 1)
		v = append(v, nal...)
	}
	units, err := NewAnnexBSplitter().SplitAll(v)
	if err != nil || len(units) != 4 {
		t.Fatalf("應切出 4 幀，實際 %d（err=%v）", len(units), err)
	}
	if bytes.Contains(units[2].Data, []byte{0, 0, 0, 1, 0x06}) || bytes.Contains(units[2].Data, []byte{0, 0, 0, 1, 0x67}) {
		t.Error("SEI／SPS 不應在前一個 P 幀裡")
	}
	if !units[3].IsKeyframe || !bytes.Contains(units[3].Data, []byte{0, 0, 0, 1, 0x06}) {
		t.Error("SEI 應留在 IDR 的 AU 裡")
	}
}

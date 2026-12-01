# str0m-sender 建置筆記

## 建置

> 這段原本寫「尚未編譯過」，是舊 repo（沙箱階段）的狀態。現在已在 Mac 上建置並通過 M0 量測，舊說明不再適用。

```
cargo build --release --manifest-path ~/code/with_mi/spikes/webrtc-str0m/Cargo.toml
```

產物：`spikes/webrtc-str0m/target/release/str0m-sender`（`scripts/41-ios-session.sh`、`scripts/lib/run-memtest.sh` 直接使用）。

## 版本敏感介面清單（第一次建置失敗時先看這幾個）

str0m 在小版本之間改過下列介面。若報錯，優先對照 `cargo doc --open` 或
`~/.cargo/registry/src/*/str0m-*/src/lib.rs` 修正：

| 位置 | 本程式碼用法 | 可能的其他版本寫法 |
|---|---|---|
| `Rtc::builder()` | `.clear_codecs().enable_h264(true).set_ice_lite(true)` | 舊版無 `clear_codecs()`，需逐一 `enable_vp8(false)` 等 |
| `SdpApi::add_media` | `add_media(kind, dir, None, None, None)` | 參數數量在 0.5→0.6 從 4 個變 5 個（多了 `dtx`） |
| `SdpApi::apply` | 回傳 `Option<(SdpOffer, SdpPendingOffer)>` | 部分版本回傳 `Result` |
| answer 解析 | `SdpOffer::from_sdp_string(s)?.into()` | 應有 `SdpAnswer::from_sdp_string`；若存在就直接用它，較清楚 |
| `Writer::write` | `write(pt, wallclock, MediaTime, Vec<u8>)` | `MediaTime::new(ts, freq)` 的 `freq` 型別在版本間從 `u64` 變 `Frequency` |
| `MediaTime::new` | `MediaTime::new(n, CLOCK_HZ.try_into()?)` | 舊版為 `MediaTime::new(n, 90_000)`；新版有 `MediaTime::from_90khz(n)`，若有就用它 |
| `Candidate::host` | `Candidate::host(addr, "udp")?` | 0.5 的簽名沒有 protocol 參數 |
| `str0m::net::Receive` | 結構體具名欄位 `{proto, source, destination, contents}` | 部分版本為 `Receive::new(proto, src, dst, contents)` |
| `Event::Connected` | 用來偵測協商完成 | 若該 variant 不存在，改用 `Event::MediaAdded` 或 `IceConnectionStateChange(Connected)` 單一判定 |

## H.264 payload 格式

str0m 的 H.264 packetizer（沿用 webrtc-rs 的 `H264Payloader`）吃的是
**Annex-B 位元流（含 start code）**，會自己切成 STAP-A / FU-A。
`h264.rs` 因此一律輸出 4-byte start code 的 Annex-B。

若發現接收端完全解不出畫面，第一個要驗證的就是這個假設：
把 `--send-log` 的 bytes 欄與 Wireshark 抓到的 RTP payload 比對，
確認 packetizer 真的有做 FU-A 切分（720p 的 IDR 幀必然 > MTU）。

## 已通過的驗證

`h264.rs` 有 4 個單元測試（切三幀、參數集不重複、3-byte start code、非 H.264 輸入回錯誤）。
在 Mac 上用 `cargo test -p withmi-str0m-sender` 執行，結果會進 `logs/10-build-all.log`。
這些測試不依賴 str0m，所以**即使 str0m 的 API 需要修，切幀邏輯本身是可以先驗證的**。

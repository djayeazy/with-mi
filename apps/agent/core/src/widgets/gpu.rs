//! 2.5 GPU 使用率與溫度，獨立執行緒每 5 秒取樣（外部指令與 PDH 都是同步呼叫）。
//!
//! - macOS：`ioreg` 的 IOAccelerator「Device Utilization %」，不需要 sudo。規格原訂 macmon（IOReport 私有 API，
//!   隨 macOS 更新可能失效），這個值是公開的 IORegistry，風險較低，但沒有 GPU 功耗。溫度由 sysmon 從 sysinfo 感測器取。
//! - Windows：PDH「GPU Engine」3D 引擎使用率（各家 GPU 通用）；溫度用 NVML，只有 NVIDIA，AMD／Intel 顯示 N/A。

use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gpu {
    pub usage: Option<f64>,
    pub temp: Option<f64>,
}

pub fn start() -> Arc<Mutex<Gpu>> {
    let latest = Arc::new(Mutex::new(Gpu::default()));
    let out = latest.clone();
    std::thread::spawn(move || {
        let mut source = Source::new();
        loop {
            *out.lock().unwrap() = source.sample();
            std::thread::sleep(Duration::from_secs(5));
        }
    });
    latest
}

/// `ioreg -rc IOAccelerator -d1` 的輸出 → 使用率（多個裝置取最大值）
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse_ioreg(text: &str) -> Option<f64> {
    const KEY: &str = "\"Device Utilization %\"=";
    text.match_indices(KEY)
        .filter_map(|(i, _)| {
            let rest = &text[i + KEY.len()..];
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            rest[..end].parse::<f64>().ok()
        })
        .reduce(f64::max)
}

#[cfg(target_os = "macos")]
struct Source;

#[cfg(target_os = "macos")]
impl Source {
    fn new() -> Self {
        Source
    }

    fn sample(&mut self) -> Gpu {
        let out = std::process::Command::new("/usr/sbin/ioreg").args(["-rc", "IOAccelerator", "-d1"]).output();
        let usage = out.ok().and_then(|o| parse_ioreg(&String::from_utf8_lossy(&o.stdout)));
        Gpu { usage, temp: None }
    }
}

#[cfg(windows)]
use win::Source;

#[cfg(windows)]
mod win {
    use super::Gpu;
    use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
    use nvml_wrapper::Nvml;
    use windows::core::w;
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
        PDH_FMT_DOUBLE, PDH_MORE_DATA,
    };

    pub struct Source {
        counter: Option<(isize, isize)>,
        nvml: Option<Nvml>,
    }

    impl Source {
        pub fn new() -> Self {
            Source { counter: open_counter(), nvml: Nvml::init().ok() }
        }

        pub fn sample(&mut self) -> Gpu {
            Gpu { usage: self.counter.and_then(|(q, c)| usage(q, c)), temp: self.nvml.as_ref().and_then(nvidia_temp) }
        }
    }

    fn open_counter() -> Option<(isize, isize)> {
        unsafe {
            let (mut query, mut counter) = (Default::default(), Default::default());
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            // 英文計數器名稱才不受 Windows 語系影響
            if PdhAddEnglishCounterW(query, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut counter) != 0 {
                return None;
            }
            PdhCollectQueryData(query); // 使用率要兩次取樣才有值
            Some((query.0 as isize, counter.0 as isize))
        }
    }

    /// 各行程的 3D 引擎使用率加總
    fn usage(query: isize, counter: isize) -> Option<f64> {
        use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY};
        unsafe {
            let (q, c) = (PDH_HQUERY(query as _), PDH_HCOUNTER(counter as _));
            if PdhCollectQueryData(q) != 0 {
                return None;
            }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA {
                return None;
            }
            // 緩衝區要對齊 ITEM，字串跟在陣列後面
            let mut buf = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); size as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1];
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buf.as_mut_ptr())) != 0 {
                return None;
            }
            let sum: f64 = buf[..count as usize].iter().map(|i| i.FmtValue.Anonymous.doubleValue).sum();
            Some(sum.clamp(0.0, 100.0))
        }
    }

    fn nvidia_temp(nvml: &Nvml) -> Option<f64> {
        nvml.device_by_index(0).ok()?.temperature(TemperatureSensor::Gpu).ok().map(f64::from)
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
struct Source;

#[cfg(not(any(target_os = "macos", windows)))]
impl Source {
    fn new() -> Self {
        Source
    }

    fn sample(&mut self) -> Gpu {
        Gpu::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析_ioreg() {
        let t = r#"  "PerformanceStatistics" = {"Tiler Utilization %"=1,"Renderer Utilization %"=3,"Device Utilization %"=12,"SplitSceneCount"=0}"#;
        assert_eq!(parse_ioreg(t), Some(12.0));
        assert_eq!(parse_ioreg("沒有這個欄位"), None);
    }
}

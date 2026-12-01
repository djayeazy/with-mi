#!/usr/bin/env python3
"""T-22：經 USB 每隔幾秒讀 iPhone 的 AppleSmartBattery，寫成 CSV。

SystemLoad（mW）是整機耗電，不受充電影響；電量停在 100% 時也看得出負載差異。
階段標籤從 --phase-file 讀（由 45-ios-power-session.sh 寫入），方便分段統計。

用法：python3 -I scripts/lib/ios-power-sample.py --udid <UDID> --out <csv> --phase-file <檔> [--interval 5]
"""
import argparse
import csv
import plistlib
import subprocess
import time

FIELDS = ["t", "phase", "system_load_mw", "system_power_in_mw", "battery_power_mw",
          "adapter_loss_mw", "instant_amperage_ma", "ui_soc", "raw_soc", "is_charging",
          "temperature_c", "voltage_mv"]


def read(udid):
    out = subprocess.run(["idevicediagnostics", "-u", udid, "ioregentry", "AppleSmartBattery"],
                         capture_output=True, timeout=20).stdout
    r = plistlib.loads(out).get("IORegistry", {})
    pt = r.get("PowerTelemetryData", {})
    return {
        "system_load_mw": pt.get("SystemLoad"),
        "system_power_in_mw": pt.get("SystemPowerIn"),
        "battery_power_mw": pt.get("BatteryPower"),
        "adapter_loss_mw": pt.get("AdapterEfficiencyLoss"),
        "instant_amperage_ma": r.get("InstantAmperage"),
        "ui_soc": r.get("CurrentCapacity"),
        "raw_soc": r.get("BatteryData", {}).get("StateOfCharge"),
        "is_charging": r.get("IsCharging"),
        "temperature_c": (r.get("Temperature") or 0) / 100,
        "voltage_mv": r.get("Voltage"),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--udid", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--phase-file", required=True)
    ap.add_argument("--interval", type=float, default=5)
    a = ap.parse_args()
    with open(a.out, "w", newline="") as f:
        w = csv.DictWriter(f, FIELDS)
        w.writeheader()
        while True:
            t0 = time.time()
            try:
                phase = open(a.phase_file).read().strip()
            except OSError:
                phase = ""
            if phase == "stop":
                return
            try:
                row = read(a.udid)
            except Exception as e:  # 單次讀取失敗不中斷取樣
                print(f"讀取失敗：{e}", flush=True)
                row = {}
            w.writerow({"t": round(t0, 1), "phase": phase, **row})
            f.flush()
            time.sleep(max(0, a.interval - (time.time() - t0)))


if __name__ == "__main__":
    main()

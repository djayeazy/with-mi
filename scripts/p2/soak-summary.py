#!/usr/bin/env python3
"""M2 soak 摘要：Agent CPU／RSS（每分鐘）＋手機遙測（fps、navFps、JS heap、斷線次數）。

用法：soak-summary.py <samples.csv> <events.jsonl>
門檻（docs/prompts/M1-M6-dispatch.md M2）：閒置 CPU < 2%、RAM < 150 MB、無記憶體持續成長、切頁 ≥ 50 fps。
"""
import csv, json, statistics, sys


def slope_per_hour(ts, vs):
    """最小平方法斜率（每小時）"""
    if len(ts) < 3:
        return 0.0
    mt, mv = statistics.mean(ts), statistics.mean(vs)
    den = sum((t - mt) ** 2 for t in ts)
    return sum((t - mt) * (v - mv) for t, v in zip(ts, vs)) / den * 3600 if den else 0.0


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(len(xs) * p))] if xs else None


rows = [r for r in csv.DictReader(open(sys.argv[1])) if r["cpu_pct"] and r["rss_kb"]]
t = [int(r["t"]) for r in rows]
cpu = [float(r["cpu_pct"]) for r in rows]
rss = [int(r["rss_kb"]) / 1024 for r in rows]
# 暖機 10 分鐘後才算記憶體成長
warm = [(a, b) for a, b in zip(t, rss) if t and a - t[0] >= 600]

fps, nav, heap, disc, conn = [], [], [], 0, 0
for line in open(sys.argv[2]):
    try:
        e = json.loads(line)
    except ValueError:
        continue
    if e.get("event") == "disconnected":
        disc += 1
    elif e.get("event") == "connected":
        conn += 1
    elif e.get("event") == "telemetry" and e["data"].get("kind") == "page":
        d = e["data"]
        fps.append(d.get("fps", 0))
        if d.get("navFps"):
            nav.append(d["navFps"])
        if d.get("jsHeapUsed"):
            heap.append((e["t"] / 1000, d["jsHeapUsed"] / 1048576))

hours = (t[-1] - t[0]) / 3600 if len(t) > 1 else 0
print(f"取樣：{len(rows)} 筆（每分鐘），{hours:.2f} 小時")
if cpu:
    print(f"Agent CPU：中位數 {statistics.median(cpu):.2f}%  p95 {pct(cpu, .95):.2f}%  最大 {max(cpu):.2f}%  （門檻 < 2%）")
    print(f"Agent RSS：中位數 {statistics.median(rss):.1f} MB  最大 {max(rss):.1f} MB  （門檻 < 150 MB）")
    if warm:
        print(f"Agent RSS 暖機後斜率：{slope_per_hour([a for a, _ in warm], [b for _, b in warm]):+.2f} MB/小時")
print(f"手機連線：connected {conn} 次、disconnected {disc} 次")
if fps:
    print(f"手機整體 fps：中位數 {statistics.median(fps):.1f}  最低 {min(fps):.1f}（{len(fps)} 筆）")
if nav:
    print(f"手機切頁／滑動 fps：中位數 {statistics.median(nav):.1f}  p5 {pct(nav, .05):.1f}（{len(nav)} 筆，門檻 ≥ 50）")
if heap:
    print(f"手機 JS heap：最後 {heap[-1][1]:.1f} MB，斜率 {slope_per_hour([a for a, _ in heap], [b for _, b in heap]):+.2f} MB/小時")

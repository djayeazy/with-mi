#!/usr/bin/env python3
"""彙整 xctrace Activity Monitor 錄到的各行程 CPU（T-17 硬體解碼旁證）。

用法：python3 -I scripts/lib/xctrace-cpu.py <檔案.trace> [行程名稱關鍵字 ...]
輸出：各行程 % CPU 的樣本數、中位數、p95、最大值，依中位數排序；
      有給關鍵字時只列名稱含關鍵字的行程，另列 CPU 最高的前 10 名。
"""
import statistics
import subprocess
import sys
import xml.etree.ElementTree as ET

XPATH = '/trace-toc/run[@number="1"]/data/table[@schema="activity-monitor-process-live"]'


def load_rows(trace):
    xml = subprocess.run(
        ["xcrun", "xctrace", "export", "--input", trace, "--xpath", XPATH],
        check=True, capture_output=True, text=True).stdout
    root = ET.fromstring(xml)
    cols = [c.findtext("mnemonic") for c in root.iter("col")]
    i_proc, i_cpu = cols.index("process"), cols.index("cpu-percent")
    # xctrace 會把重複值壓成 ref="id"，要先記住每個 id 的內容
    by_id = {}
    for el in root.iter():
        if "id" in el.attrib:
            by_id[el.attrib["id"]] = el

    def resolve(el):
        return by_id.get(el.attrib["ref"], el) if "ref" in el.attrib else el

    for row in root.iter("row"):
        cells = [resolve(c) for c in row]
        if len(cells) <= max(i_proc, i_cpu):
            continue
        name = cells[i_proc].attrib.get("fmt", "?")
        try:
            cpu = float(cells[i_cpu].text)
        except (TypeError, ValueError):
            continue
        yield name, cpu


def main():
    trace, keys = sys.argv[1], [k.lower() for k in sys.argv[2:]]
    samples = {}
    for name, cpu in load_rows(trace):
        samples.setdefault(name, []).append(cpu)

    def stats(v):
        v = sorted(v)
        return len(v), statistics.median(v), v[min(len(v) - 1, int(len(v) * 0.95))], v[-1]

    table = sorted(((n, *stats(v)) for n, v in samples.items()), key=lambda r: -r[2])
    print(f"trace={trace}")
    print(f"{'行程':<48}{'樣本':>6}{'中位數%':>10}{'p95%':>8}{'最大%':>8}")
    shown = [r for r in table if any(k in r[0].lower() for k in keys)] if keys else []
    for r in shown + [r for r in table[:10] if r not in shown]:
        print(f"{r[0][:47]:<48}{r[1]:>6}{r[2]:>10.1f}{r[3]:>8.1f}{r[4]:>8.1f}")


if __name__ == "__main__":
    main()

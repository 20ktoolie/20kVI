"""Name the card memory pools that keep growing over a run.

Reads the runtime's `card memory summary` lines (one every 30 s, in every
build) from one or more logs, splits them into runs and, for each run long
enough, fits a straight line to every pool and figure. A pool whose line
rises by at least --min-rise MB per 10 minutes and that ends at least
--min-total MB above where it started is reported as rising: retained or
leaked memory, to be told apart by whether it falls again under pressure
(`level`) or when the world changes.

    python -I -B scripts/vram_growth.py launcher.log [--json-out growth.json]
"""

from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass, field
import json
from pathlib import Path
import re
import sys

MARK = "card memory summary"
TIME = re.compile(r"(?:T|\s|^)(\d{2}):(\d{2}):(\d{2})")
FIELD = re.compile(r'(\w+)=("[^"]*"|\S+)')
# The pool list: quoted, or (as the runtime writes it) bare up to the next field.
POOLS = re.compile(r'\bpools=(?:"([^"]*)"|(.*?))(?=\s+\w+=|\s*$)')
POOL = re.compile(r"\s*([A-Za-z][\w ]*?)\s+(\d+)\s*$")
# Figures that are pools of their own, besides the `pools` list.
WATCHED = (
    "card_mb",
    "heaps_mb",
    "taken_mb",
    "kept_mb",
    "free_in_layer_heaps_mb",
    "copies_slab_kept_mb",
    "copies_slab_live_mb",
    "rt_slabs",
    "rt_live_tables",
    "pipelines",
)
# A new run: the log goes quiet this long, or the card's use falls below this share.
GAP_SECONDS = 10 * 60
RESTART_SHARE = 0.5


@dataclass
class Sample:
    seconds: int
    pools: dict[str, int]
    figures: dict[str, int]


@dataclass
class Trend:
    name: str
    first: int
    last: int
    peak: int
    per_10_min: float


@dataclass
class Report:
    minutes: float
    too_short: bool
    card_first: int = 0
    card_last: int = 0
    card_peak: int = 0
    target: int = 0
    level_peak: int = 0
    over_target_samples: int = 0
    rising: list[Trend] = field(default_factory=list)


def parse(text: str) -> Sample | None:
    if MARK not in text:
        return None
    time = TIME.search(text)
    if not time:
        return None
    h, m, s = (int(g) for g in time.groups())
    pools: dict[str, int] = {}
    figures: dict[str, int] = {}
    listed = POOLS.search(text)
    if listed:
        for part in (listed.group(1) if listed.group(1) is not None else listed.group(2)).split(","):
            hit = POOL.match(part)
            if hit:
                pools[hit.group(1).strip()] = int(hit.group(2))
        text = text[: listed.start()] + text[listed.end() :]
    for key, value in FIELD.findall(text):
        if re.fullmatch(r"-?\d+", value):
            figures[key] = int(value)
    return Sample(h * 3600 + m * 60 + s, pools, figures)


def samples(lines: list[str]) -> list[Sample]:
    found: list[Sample] = []
    day = 0
    for text in lines:
        s = parse(text)
        if s is None:
            continue
        # A clock that runs backwards by more than an hour passed midnight.
        if found and s.seconds + day < found[-1].seconds - 3600:
            day += 86400
        s.seconds += day
        found.append(s)
    return found


def runs(found: list[Sample]) -> list[list[Sample]]:
    out: list[list[Sample]] = []
    for s in found:
        if out:
            prev = out[-1][-1]
            card, before = s.figures.get("card_mb", 0), prev.figures.get("card_mb", 0)
            restarted = before > 0 and card < before * RESTART_SHARE
            if not restarted and s.seconds - prev.seconds <= GAP_SECONDS:
                out[-1].append(s)
                continue
        out.append([s])
    return out


def slope_per_10_min(points: list[tuple[int, int]]) -> float:
    n = len(points)
    if n < 2:
        return 0.0
    mx = sum(t for t, _ in points) / n
    my = sum(v for _, v in points) / n
    var = sum((t - mx) ** 2 for t, _ in points)
    if var == 0:
        return 0.0
    cov = sum((t - mx) * (v - my) for t, v in points)
    return cov / var * 600


def growth(run: list[Sample], min_minutes: float = 20, min_rise: float = 20, min_total: int = 100) -> Report:
    minutes = (run[-1].seconds - run[0].seconds) / 60 if run else 0.0
    report = Report(minutes=minutes, too_short=minutes < min_minutes)
    if not run:
        return report
    cards = [s.figures.get("card_mb", 0) for s in run]
    report.card_first, report.card_last, report.card_peak = cards[0], cards[-1], max(cards)
    report.target = run[-1].figures.get("target_mb", 0)
    report.level_peak = max(s.figures.get("level", 0) for s in run)
    report.over_target_samples = sum(s.figures.get("over_target_samples", 0) for s in run)
    if report.too_short:
        return report
    series: dict[str, list[tuple[int, int]]] = {}
    for s in run:
        for name, value in s.pools.items():
            series.setdefault(name, []).append((s.seconds, value))
        for name in WATCHED:
            if name in s.figures:
                series.setdefault(name, []).append((s.seconds, s.figures[name]))
    for name, points in series.items():
        rate = slope_per_10_min(points)
        first, last = points[0][1], points[-1][1]
        if rate >= min_rise and last - first >= min_total:
            report.rising.append(Trend(name, first, last, max(v for _, v in points), rate))
    report.rising.sort(key=lambda t: t.per_10_min, reverse=True)
    return report


def describe(i: int, r: Report) -> str:
    head = f"Run {i}: {r.minutes:.0f} min, card {r.card_first} -> {r.card_last} MB (peak {r.card_peak}, target {r.target})"
    head += f", pressure level up to {r.level_peak}, over-target samples {r.over_target_samples}"
    if r.too_short:
        return head + "\n  too short to judge growth"
    if not r.rising:
        return head + "\n  no pool kept rising"
    rows = [f"  {t.name:<24} {t.first:>6} -> {t.last:>6} MB (peak {t.peak}), {t.per_10_min:+.0f} MB per 10 min" for t in r.rising]
    return head + "\n  rising:\n" + "\n".join(rows)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("logs", nargs="+", type=Path)
    ap.add_argument("--min-minutes", type=float, default=20)
    ap.add_argument("--min-rise", type=float, default=20, help="MB per 10 minutes")
    ap.add_argument("--min-total", type=int, default=100, help="MB from first to last sample")
    ap.add_argument("--json-out", type=Path)
    args = ap.parse_args(argv)
    lines: list[str] = []
    for path in args.logs:
        lines += path.read_text(encoding="utf-8", errors="replace").splitlines()
    reports = [growth(r, args.min_minutes, args.min_rise, args.min_total) for r in runs(samples(lines))]
    if not reports:
        print(f"no '{MARK}' lines found")
        return 1
    for i, r in enumerate(reports, 1):
        print(describe(i, r))
    if args.json_out:
        args.json_out.write_text(json.dumps([asdict(r) for r in reports], indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())

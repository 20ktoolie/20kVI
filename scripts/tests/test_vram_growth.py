"""Tests for scripts/vram_growth.py. Run: python -I -B scripts/tests/test_vram_growth.py"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import vram_growth  # noqa: E402


def line(time: str, pools: str, card: int, **fields: int) -> str:
    rest = " ".join(f"{k}={v}" for k, v in fields.items())
    return (
        f"2026-12-19T{time}.000Z  INFO larp_gpu::cardmem: card memory summary "
        f'pools="{pools}" card_mb={card} budget_mb=11500 target_mb=11140 {rest}'
    )


class Parse(unittest.TestCase):
    def test_a_summary_line_gives_its_time_pools_and_figures(self) -> None:
        s = vram_growth.parse(line("10:00:00", "Textures 4914, Streamed 1900", 9000, level=0, kept_mb=300))
        self.assertIsNotNone(s)
        assert s is not None
        self.assertEqual(s.seconds, 10 * 3600)
        self.assertEqual(s.pools, {"Textures": 4914, "Streamed": 1900})
        self.assertEqual(s.figures["card_mb"], 9000)
        self.assertEqual(s.figures["kept_mb"], 300)

    def test_the_unquoted_pool_list_of_the_runtime_log_is_read_whole(self) -> None:
        text = (
            "2026-12-19T10:00:30.123456Z  INFO larp_gpu::cardmem: card memory summary "
            "pools=Textures 4914, Streamed 1900, Copies 1604 ram_mb=21000 card_mb=9000 level=1"
        )
        s = vram_growth.parse(text)
        assert s is not None
        self.assertEqual(s.seconds, 10 * 3600 + 30)
        self.assertEqual(s.pools, {"Textures": 4914, "Streamed": 1900, "Copies": 1604})
        self.assertEqual(s.figures["ram_mb"], 21000)
        self.assertEqual(s.figures["level"], 1)

    def test_other_lines_are_skipped(self) -> None:
        self.assertIsNone(vram_growth.parse("2026-12-19T10:00:00Z INFO dstorage: workers workers=2"))

    def test_a_new_run_starts_where_the_card_use_falls_back_to_little(self) -> None:
        text = "\n".join(
            [
                line("10:00:00", "Streamed 100", 6000),
                line("10:10:00", "Streamed 900", 10000),
                line("11:00:00", "Streamed 80", 2000),
                line("11:10:00", "Streamed 90", 6000),
            ]
        )
        runs = vram_growth.runs([s for s in map(vram_growth.parse, text.splitlines()) if s])
        self.assertEqual([len(r) for r in runs], [2, 2])


class Growth(unittest.TestCase):
    def test_a_pool_that_keeps_rising_is_named_and_a_steady_one_is_not(self) -> None:
        text = "\n".join(
            line(f"10:{m:02d}:00", f"Copies {600 + 10 * m}, Textures 4900", 9000 + 10 * m, level=0)
            for m in range(0, 60, 5)
        )
        samples = [s for s in map(vram_growth.parse, text.splitlines()) if s]
        report = vram_growth.growth(samples, min_minutes=20)
        names = [g.name for g in report.rising]
        self.assertIn("Copies", names)
        self.assertNotIn("Textures", names)
        copies = next(g for g in report.rising if g.name == "Copies")
        self.assertEqual(copies.first, 600)
        self.assertEqual(copies.last, 600 + 10 * 55)
        self.assertAlmostEqual(copies.per_10_min, 100.0, places=3)

    def test_a_short_run_says_it_is_too_short(self) -> None:
        text = "\n".join(line(f"10:0{m}:00", "Copies 600", 9000) for m in range(3))
        samples = [s for s in map(vram_growth.parse, text.splitlines()) if s]
        self.assertTrue(vram_growth.growth(samples, min_minutes=20).too_short)


if __name__ == "__main__":
    unittest.main()

"""KotoScope-Bench dataset builder.

The pipeline never reads KotoScope's own reading generator or term extractor
(``crates/kotoscope-reading``, ``crates/kotoscope-context``, ``crates/*/data``):
gold data must stay independent of the system under evaluation.
"""

BENCH_NAME = "kotoscope-bench"
BENCH_VERSION = "0.1.0"

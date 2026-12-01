"""The two-job split of the full Python suite.

The nightly's Python job runs `pytest python/tests` in 57 minutes on a fast runner and 105 on
a slow one, against a 120-minute ceiling, on one 4-vCPU runner. The lever is a second runner:
the full surface emits the same command twice, with `AZOTH_PYTEST_SHARD=0` and `=1`, and each
job keeps its half. Measured after the split (nightly run 46661229447), the two walls were 36
and 42 minutes.

**The unit is the module.** An `xdist_group` is a module-level `pytestmark` that keeps a file's
tests on one worker, and splitting those across two processes would break the reason the group
exists - so every module goes to exactly one shard, whole.

**The weight is measured seconds where they are known.** The modules the nightly's
`--durations=25` names carry the seconds they took (run 46615356628); everything else is
counted at `DEFAULT_ITEM_SECONDS` per collected item, which is the long tail's measured
average. The assignment is greedy longest-processing-time: modules in descending weight, each
to the currently lighter shard, so the two differ by at most the heaviest module (and in
practice by far less, because the tail is thousands of small modules). Both jobs collect the
same items and compute the same assignment, so neither has to know what the other is doing.
"""

from __future__ import annotations

import os
from collections import Counter
from collections.abc import Iterable

import pytest

SHARD_ENV = "AZOTH_PYTEST_SHARD"

#: Seconds by module for the tail the nightly's `--durations=25` reports (run 46615356628).
#: The items it names in `models/test_model_contract.py` alone sum to ~3.7 ks of the run's
#: 13.7 ks of worker time; a module not listed is weighed by its item count instead.
SHARD_SECONDS: dict[str, float] = {
    "python/tests/models/test_model_contract.py": 4500.0,
    "python/tests/test_cross_impl.py": 900.0,
    "python/tests/test_cross_impl_slow.py": 1100.0,
    "python/tests/test_degenerate_sweep.py": 1200.0,
    "python/tests/test_gen_python_bridge.py": 900.0,
    "python/tests/test_process_layer_diff.py": 300.0,
    "python/tests/test_layer_diff.py": 400.0,
}

#: What one collected item of an unlisted module costs. The run's worker time (3,420 s of wall
#: x 4 workers = 13,680 s) minus the listed modules' 9,300 s is 4,380 s, over the 7,607 items
#: those modules do not own.
DEFAULT_ITEM_SECONDS = 0.58


def _module(nodeid: str) -> str:
    """The node id's module: the part before the first `::`, which is the file path."""
    return nodeid.split("::", 1)[0]


def weights_by_module(items: Iterable[str]) -> dict[str, float]:
    """Each module's estimated seconds, measured where the table has them."""
    counts = Counter(_module(nodeid) for nodeid in items)
    return {
        module: SHARD_SECONDS.get(module, count * DEFAULT_ITEM_SECONDS)
        for module, count in counts.items()
    }


def assignment(nodeids: Iterable[str]) -> dict[str, int]:
    """The shard each module belongs to, as `{module: 0 | 1}`.

    Greedy longest-processing-time: descending weight (ties by name, so neither the order nor
    the result depends on collection order), each module to the shard carrying less so far.
    """
    weights = weights_by_module(nodeids)
    totals = [0.0, 0.0]
    assigned: dict[str, int] = {}
    for module in sorted(weights, key=lambda module: (-weights[module], module)):
        shard = 0 if totals[0] <= totals[1] else 1
        assigned[module] = shard
        totals[shard] += weights[module]
    return assigned


def keep_for_shard(items: list[pytest.Item]) -> None:
    """Drop the other shard's items when `AZOTH_PYTEST_SHARD` names one.

    Unset - every scoped lane - the list is untouched.
    """
    shard = os.environ.get(SHARD_ENV)
    if shard not in ("0", "1"):
        return
    shards = assignment(item.nodeid for item in items)
    items[:] = [item for item in items if shards[_module(item.nodeid)] == int(shard)]

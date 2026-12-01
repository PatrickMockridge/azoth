"""The full suite's two-job split: a partition, module-whole, balanced by measured weight."""

from __future__ import annotations

from types import SimpleNamespace
from typing import Any

import pytest

import _shard


def _nodeids(modules: list[tuple[str, int]]) -> list[str]:
    return [f"{module}::test_{index}" for module, count in modules for index in range(count)]


def test_every_module_goes_to_exactly_one_shard() -> None:
    modules = ["python/tests/a.py", "python/tests/b.py", "python/tests/models/c.py"]
    assigned = _shard.assignment(_nodeids([(module, 3) for module in modules]))

    assert set(assigned) == set(modules)
    assert set(assigned.values()) <= {0, 1}


def test_the_two_shards_are_a_partition_of_the_collected_items(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    nodeids = _nodeids(
        [("python/tests/a.py", 7), ("python/tests/b.py", 9), ("python/tests/c.py", 2)]
    )
    kept: list[list[str]] = []
    for shard in ("0", "1"):
        monkeypatch.setenv(_shard.SHARD_ENV, shard)
        items: list[Any] = [SimpleNamespace(nodeid=nodeid) for nodeid in nodeids]
        _shard.keep_for_shard(items)
        kept.append([item.nodeid for item in items])

    assert not set(kept[0]) & set(kept[1]), "an item must not run on both runners"
    assert sorted(kept[0] + kept[1]) == sorted(nodeids), "and together they are the suite"


def test_a_modules_items_are_never_split_between_shards() -> None:
    nodeids = _nodeids([("python/tests/a.py", 7), ("python/tests/b.py", 9)])
    assigned = _shard.assignment(nodeids)
    for shard, kept in (
        (0, {nodeid for nodeid in nodeids if assigned[nodeid.split("::", 1)[0]] == 0}),
        (1, {nodeid for nodeid in nodeids if assigned[nodeid.split("::", 1)[0]] == 1}),
    ):
        assert kept or shard == 1
        for module in {nodeid.split("::", 1)[0] for nodeid in nodeids}:
            whole = {nodeid for nodeid in nodeids if nodeid.startswith(f"{module}::")}
            assert whole <= kept or not (whole & kept), f"{module} is split"


def test_without_the_variable_nothing_is_dropped(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv(_shard.SHARD_ENV, raising=False)
    nodeids = _nodeids([("python/tests/a.py", 3)])
    items: list[Any] = [SimpleNamespace(nodeid=nodeid) for nodeid in nodeids]
    _shard.keep_for_shard(items)

    assert [item.nodeid for item in items] == nodeids


def test_the_shards_are_balanced_by_the_measured_weights() -> None:
    """The heavy modules go on opposite shards and the tail fills the difference."""
    heavy = [(module, 1) for module in _shard.SHARD_SECONDS]
    tail = [(f"python/tests/tail_{index}.py", 50) for index in range(300)]
    nodeids = _nodeids(heavy + tail)

    assigned = _shard.assignment(nodeids)
    weights = _shard.weights_by_module(nodeids)
    totals = [0.0, 0.0]
    for module, shard in assigned.items():
        totals[shard] += weights[module]

    assert min(totals) > 0
    difference = abs(totals[0] - totals[1])
    assert difference <= 0.02 * sum(totals), (totals, difference)

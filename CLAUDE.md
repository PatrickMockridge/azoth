# azoth

azoth is a chemical-engineering calculation library (thermodynamics, hydraulics,
heat transfer) with an agentic layer on top.

- **Skills** live in `skills/`, each a `SKILL.md`. To load them into Claude Code,
  run `python tools/export_skills.py --target claude` (writes `.claude/skills/`).
- **Orchestration** is in `agents/README.md`. Four compositions run: the default
  planning hierarchy (`agents/hierarchy/README.md`), a HAZOP team of four roles
  (`agents/hazop/README.md`), an intake team of four roles (`agents/intake/README.md`) and a
  paired engineer with an originator and a checker (`agents/engineer/README.md`); HAZOP,
  intake and the pair are exported to `.claude/agents/` and `.opencode/agents/`, and
  `/hazop`, `/intake` or `/engineer-pair` starts one.
- **Runtime**: `python tools/launch_dsh.py` starts DeepSeek Harness with the skills, the
  one preset roster (planner hierarchy, engineer pair, deliverable experts and the two
  studies; `--no-team` chooses the solo engineer as the web default), the calculation
  plugin and the demo flowsheet; `--check` is the
  read-only probe, and a launch requires `--permission-mode read-only|workspace-write`.
  DeepSeek, OpenAI, Anthropic, Kimi and MiniMax routes are mounted; keyed models only — a
  web start with no configured provider points at Settings → Models and freezes the
  composer. Once a key resolves, that provider's default model is selected automatically.
  `--provider` is the headless route and default; `--model` needs it and headless requires
  both. `--persona software` uses DSH's coding preset instead.
  `pip install '.[agent]'` supplies the SDK's bundled runtime when `dsh` is not on PATH;
  the skills themselves need no runtime.

## Finding a calculation

- **The index**: `agents/index.toml` lists every id with its purpose, verification status,
  DSH group and covering skills; `docs/src/agentic/calculation-index.md` is the readable
  version, and `docs/src/agentic/choosing-a-calculation.md` maps broad situations to
  families. Choose from these, never from memory.
- **The runtime path**: `python -m azoth.harness catalogue --query "relief valve"`,
  `--namespace process`, or `--group core`; then `spec <id>` for units, range and
  assumptions; then `run <id> --inputs-json '{...}'`.
- **The ladder**: prefer a `verified`/`partially_verified` azoth id over a `screening`
  placeholder; if no id exists, report the gap instead of inventing a number. Read the
  warnings and provenance before using a result.
- `python tools/gen_agent_index.py --check` keeps the index current; the generator is
  stdlib-only and runs in `spec-validate`.

## Writing code

The gate verifies what was written; it is not how the code is discovered. A kernel typed
from a skim and patched until a test turns green is the failure this section prevents.
`AGENTS.md` carries the port law — every value names its NeqSim source — and binds a reader
of this file.

- **A port over roughly 500 lines starts in plan mode.** The plan carries the behaviour
  table: every state variable, phase getter and its volume convention, unit conversion,
  phase label, flash dispatch, output getter and post-store mutation, default, cap and
  fallback, each naming its NeqSim member. A second reader checks the table against the
  class source before the first kernel; a row that cannot be filled is a stop-and-report,
  not a guess. No kernel is written before the plan is approved.
- **One probe, all the state**, before the first kernel; its full case before the second
  kernel exists. The mirror is arithmetic, not discovery.
- **One build, one test run.** A red result goes back to the table, not into a patch.
  Rerunning a test file while editing is the symptom of a missing table.
- **One order for the edits** — kernel and spec, generators, build, test — so no file is
  regenerated twice. Format and lint are checks, not editors.
- **The commit lane before each commit; CI runs the PR gate.** `python tools/test_scope.py
  --run` is the commit lane: the diff's tests and its narrow checks, 5 minutes, dirty tree
  allowed. `--checks-only --run` is the same checks without the tests, seconds. The push
  lane is CI's and runs once per PR; a local copy needs `AZOTH_LOCAL_LANE=1`, and a tranche
  runs once at close-out.

## Running tests and builds

This box has 47 GiB RAM and 2 GiB swap, with no OOM guard (`systemd-oomd` inactive,
`earlyoom` absent), so a runaway thrashes the desktop instead of failing one process.

- **`python tools/test_scope.py --run` is the gate, and it is the commit lane by default.**
  It reads the diff and runs what it reaches: the crates whose sources changed *and every
  crate that depends on them*, and the Python mirror of each of those crates — a kernel
  change runs `test_cross_impl.py`, because that agreement test is the whole reason every
  calculation is written twice. A path it cannot place is an error rather than a shrug, and
  so is a path a rule *claims and then places nowhere*. `--explain` says why each command is
  there; the generator subset is the diff's (a test or docs change asks none, a generated
  file asks its own), and the checks run first, because a stale generated file is minutes to
  find and an hour to be told about by a test. The checks are the diff's narrow set —
  `ruff` and `rustfmt` on the changed files, whole-package `mypy` when Python changed, and
  the spec/port checks when their trees changed — not the five flat jobs CI runs on every
  push.
- **Four lanes, each with a wall-clock budget.** `iterate` is the commit lane and the default
  for `--run`: the diff's narrow checks and tests, no close-out, the `slow_sweep`-marked
  sweeps deselected, 5 minutes. `push` is the PR lane CI runs: the scoped tests plus all the
  unconditional CI checks, 15 minutes. `tranche` is the close-out: the push set with each
  reached sweep narrowed to the ids the scope selected, 20 minutes. `nightly` is the whole
  tree, 60 minutes, and it is CI's — `--lane nightly --run` is refused and `--full` forces
  that render. `--estimate` prints the minutes before they are spent, and every `--run`
  prints the estimate first. **The budgets are ceilings: `--max-minutes` may only lower
  one** — a diff too wide for the push lane is `--lane tranche` (20 minutes) or CI, never a
  longer push. A local run that spends its budget kills the whole process group. **Never
  run `pytest python/tests`; it is nightly-only and the guard refuses it.**
  `AZOTH_PYTEST_WORKERS` (`0` disables) sets the xdist worker count.
- **A push or tranche lane runs against a commit.** `--lane push|tranche --run` refuses a
  dirty tree; `--lane iterate` (5 minutes) is the dirty-tree lane. Commit the slice, run
  `python tools/test_scope.py --run` (the commit lane), push, and report CI's run in the
  next message; the push lane is CI's, and a local copy is refused unless
  `AZOTH_LOCAL_LANE=1`. A tranche runs once at close-out. **No single heavy command runs
  longer than 30 minutes** — `tools/gated.sh` enforces that ceiling and the lane budgets are
  tighter. An hour-long test is not something an agent starts on its own.
- **Three checks say whether the scoped set is worth trusting.** `--audit` walks every
  tracked path through the table, so the day a directory is added and no rule knows it the
  gate says so; `--verify-selection` collects every emitted target and refuses one that
  selects nothing, because an empty collection is a green run over nothing; and the scoped
  Python run is instrumented (`AZOTH_COVERAGE=1`), with `tools/check_coverage.py` refusing a
  changed file no line of which ran — a target can collect forty tests and touch none of the
  code the diff changed. It asserts one fact per file, never a percentage: a threshold is a
  number to game, and the file nobody touched keeps its zero.
- **Mutation testing is not run, deliberately.** The instrument this repository already has is
  an independent second implementation, which catches the class a mutation score proxies for —
  a wrong operator in one language — at the cost of one comparison rather than N mutant
  builds. That is a stated limit, not an oversight.
- **On a push, five jobs run whatever the diff says** — `spec-validate`, `rust-lint`
  (`cargo fmt` only; the workspace clippy is in the nightly), `python-lint`, `provenance` and
  `scope` itself, all flat-cost and build-free — and **the other eleven run only if the diff
  reaches them**. `tools/test_scope.py --plan` makes that decision once, in the `scope` job,
  and every job reads its own line, so a job that does not run is a job the summary said
  `false` about rather than an absence nobody explained. Every job has a
  `timeout-minutes`, so a hung run fails rather than spending the afternoon.
- **The whole suite runs nightly**, 04:17 UTC, in `.github/workflows/nightly.yml` — which
  *calls* `ci.yml` with `mode: full` rather than repeating it, so "the nightly runs
  everything" is a fact about one list. It is the only thing that runs the tests no diff
  claimed, so it is not a thing to type, and a red one is a finding to triage rather than
  scenery.
- **The trade this buys, stated plainly:** a push is verified against what it reaches, not
  against the tree, so something the nightly would have caught can be red for up to a day.
  That is what it costs to stop paying an hour per change. A release tag requires the same
  full surface, and `release.yml` runs it before building a wheel.
- **Wrap every heavy command** in `tools/gated.sh`: it runs the command under
  `systemd-run --user --scope -p MemoryMax=12G -p MemorySwapMax=0` and caps the JVM
  heap at 2 GiB. Heavy = `cargo build|test|clippy|run|bench`, `pytest`, `maturin`,
  `lake`, `wasm-pack`, `mdbook`, any `java`/`javac`. `tools/oracle_sweep.py` spawns one
  `javac` plus ~124 JVMs, each defaulting to an 11.8 GiB heap.
- `-j 10` on cargo; `--test-threads 10` after `--` on tests.
- Never run two heavy commands at once.
- `.claude/hooks/guard_bash.py` (a PreToolUse hook) enforces the wrapper and refuses a
  repo-wide test run. **It resolves the command inside the wrapper**, because the wrapper
  satisfies the memory cap and not the width rule; `timeout` is resolved past its duration
  for the same reason. `AZOTH_FULL_GATE=1`, visible in the transcript, is the only way past
  that refusal — for the rare local full run, not for a push. **The hook is tracked, and a
  checkout whose copy differs from `HEAD` runs an older policy.** `tools/check_guard.py`
  fails the gate on it: on 2026-10-22 a stale eight-kilobyte copy let `timeout 900 java …`
  run ungated and a push lane run at 35 minutes. If `git ls-files .claude/hooks/guard_bash.py`
  prints nothing or the file differs from `HEAD`, stop and restore it
  (`rm .claude/hooks/guard_bash.py && git checkout -- .claude/hooks/guard_bash.py`).

## Version bumps

A version bump is one task from the manifests to the published artifact. It is not done at
the commit, and a tree that already names the new version still owes the tag and the
release. When a bump is requested:

1. Bump every copy `python tools/check_versions.py` enumerates - `Cargo.toml` and the
   `azoth-*` rows of `Cargo.lock`, `pyproject.toml`, `python/src/azoth/__init__.py`, both
   `ui/package*.json` fields, the two DSH manifests, `lean/lakefile.toml`, and
   `azoth-engine` in `uv.lock` - then run `uv lock` and `python tools/gen_ui_fixtures.py`
   (the fixtures record the version); `check_versions.py` and `gen_ui_fixtures.py --check`
   must pass.
2. Commit, push and merge the change (or land it on `main`).
3. Tag the merged commit `v<version>` and push the tag. The tag is the release trigger;
   a PyPI version can be uploaded only once, so build the wheel locally and check its
   metadata before tagging.
4. Watch `release.yml` to completion and verify the version at
   `https://pypi.org/pypi/azoth-engine/json` and in the GitHub release. The task is done
   when both name it. If a job fails, fix and rerun from the failed stage; do not report
   "bumped" from the tree.

The release gate is `ci.yml` in `mode: full`, so a scoped green PR is not enough: the
tag's gate must pass before a version is uploadable. **The version is one plain string.**
`check_versions.py` compares byte-for-byte; Cargo and npm reject the Python spelling
`0.2.0b0`, and uv canonicalises a SemVer `0.2.0-beta.0` to `0.2.0b0`, so a pre-release
suffix cannot pass both locks. A beta is the PyPI classifier
(`Development Status :: 4 - Beta`), not a version suffix.


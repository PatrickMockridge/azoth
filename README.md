# azoth

[![PyPI](https://img.shields.io/pypi/v/azoth-engine.svg)](https://pypi.org/project/azoth-engine/)

Chemical-engineering calculations — equations of state, flashes, property models, and the
hydraulics and heat transfer around them — **written twice from one declaration, once in
Rust and once in Python**, with an agentic layer on top. The algorithms are ported from
[NeqSim](https://github.com/equinor/neqsim) under Apache-2.0 and credited in
[`NOTICE`](NOTICE).

## Try the editor

**[Open the flowsheet editor →](https://patrickmockridge.github.io/azoth/)** ·
**[Read the user manual →](https://patrickmockridge.github.io/azoth/manual/)**

![The editor showing the demo flowsheet](docs/src/images/editor.png)

Nothing to install. The editor and the calculation engine are compiled to WebAssembly and run in
your browser; no case is uploaded and no server is behind the page.

1. The demo flowsheet — two feeds meeting at a mixer, then a pump, heater, separator and live recycle — opens on its own.
2. Press **Solve** to run it. Temperatures, pressures and flows appear on the drawing, and the
   Workbook lists every stream.
3. Click a unit operation or a stream to read its inputs, its results and where the model came
   from. Case → Examples opens other worked cases.

azoth is in beta. The port is incomplete and every shipped model is marked `unverified` or
`partially_verified`, so **use the results at your own risk** — [the book says why and what is
missing](docs/src/index.md#use-at-your-own-risk).

## Every number says what it rests on

The hazard this library is organised against is not a crash. It is a number that looks
reasonable, goes into a design, and has nothing about it saying where it came from.

So a result is **self-describing**. Ask it, and it names the calculation it is the answer to,
the spec and both kernels with a SHA-256 of each, the source the equation is attributed to,
how far its answer is externally checked, and which declared checks *this call* could not
evaluate:

```python
r = azoth.hydraulics.darcy_weisbach(
    0.02, q(100.0, "m"), q(0.1, "m"), q(998.0, "kg/m**3"), q(1.5, "m/s")
)
r.provenance.verification  # 'source_needed' - a source was sought and not found
r.provenance.skipped_checks  # ('re',) - the Reynolds bound was never reached
r.provenance.rust_sha256  # the bytes of the kernel that produced this number
```

The last line is the one that changes what is possible. It is not a claim in a manual; it is
a claim a machine can check against the tree, and
`python/tests/test_provenance.py` recomputes all 567 of them. `r.to_json()`
carries the block, so the same holds for a result written to a file, served over MCP, or
handed to an agent.

**That is what an agent needs in order to justify a number, and what a reviewer needs in
order to accept one.** An agent calling this library cannot present a value without
presenting where it came from, and neither can quietly present one whose bounds were never
checked — "checked and fine" and "never checked" are different states, and the block keeps
them different.

## Why azoth

- **Two implementations, mirrored.** Every calculation is written twice by hand — one Rust
  kernel, one Python kernel — from the same declaration, and neither is a wrapper over the
  other. What differs between them is what each is good for, not which one computes: Rust is
  compile-time safe, expresses the process calculus natively and composes into large or many
  concurrent simulations that run in minutes where Python takes days, while Python is where
  the ecosystem is — notebooks, data science, AI SDKs. Both are complete, so the two are
  compared case by case, and a disagreement is a finding.
- **A spec file is the source.** One TOML per calculation declares its inputs, outputs,
  ranges, assumptions and tests; generators compile it into Rust, Python, the type stubs,
  the docs and the tests, and CI fails on any drift.
- **Provenance is split three ways.** A validation case is `verified`, `unverified` or
  `source_needed`; a shipped value carries a `verify_status`; a spec refuses to carry a
  status field at all.
- **NeqSim is what azoth is a port of, so a disagreement with it is the interesting
  failure.** Its numbers are committed beside the Java driver that prints them rather than
  copied on trust, and a divergence is a finding to *explain* - starting from the
  assumption that azoth is the one that is wrong. "A divergence is a finding, never a
  failure" reads the other way round, and that reading cost a session: a probe that
  subtracted the wrong quantity reported a NeqSim defect that was azoth's own.
- **An agentic layer.** 106 skills under `skills/` teach an agent to call the library,
  and the HAZOP and intake teams chain them; a planning hierarchy and a paired engineer
  compose the rest. `python tools/launch_dsh.py` starts DeepSeek
  Harness with an engineering persona, a welcome card, the skills, a calculation plugin
  for every registered id, and the default demo flowsheet. A calculation run can also be
  emitted as an r-gen claim bundle — the spec, result, both implementations' agreement and
  the external cases as anchored evidence — with `python -m azoth.rgen`. An engineering
  study can be emitted as a q-os coordination packet — scope coverage, claims that name
  their card and EOS, recorded signatures, limits and r-gen references — with
  `python -m azoth.qos`.

## The Azoth agent app

The Azoth agent app runs on DeepSeek Harness (`dsh`) — MIT-licensed, plugin-first, and a
`0.2` developer preview. Azoth owns the product surface, skills, calculations, planning
guard and workspace flow; DSH is the runtime. The launcher exports the skills, pins the
checkout as the session workspace, renders the profile overlay, and starts it:

```bash
python tools/launch_dsh.py --check                                    # read-only probe
python tools/launch_dsh.py web --permission-mode read-only            # browser UI, DeepSeek
python tools/launch_dsh.py web --permission-mode read-only --provider openai --model gpt-5.5
python tools/launch_dsh.py headless --permission-mode read-only "Size a pump for 100 m³/h"
```

The task-oriented manual is [Running the Azoth app](https://patrickmockridge.github.io/azoth/manual/using/deepseek-harness.html),
and the normative contract is [the integration contract](docs/src/agentic/harness.md).

The default experience mounts the planning hierarchy: a planner root, the group leads,
one specialist per catalog skill, and a reviewer, with the `AGENTS.md` instructions, the 106
skills and the demo flowsheet. It also registers the solo `azoth-engineer` and the paired
`azoth-engineer-checker` presets, and the new-session agent-preset chip selects the mode per
session. It shows a welcome card that distinguishes FEED from a browser front end.
A report, data table, notebook, drawing or calculation sheet also passes through five
deliverable experts before it is issued — `azoth-report-editor`, `azoth-data-scientist`,
`azoth-data-visualiser`, `azoth-drawing-checker` and `azoth-calculation-checker` — spawned
by the planner after assembly and by the paired checker before it signs; they return
numbered findings and the drafting agent applies them.
`--max-agents` sets the live subagent pool; `--no-team` chooses the solo engineer as
the web default; `--persona software` leaves DSH's coding preset in place.

The web app opens on the **Project** tab: the agent tree, a Gantt of contract phases, the
producer/checker matrix and a challenge composer, with a typed delegation form. The Studio
and Project header show the absolute workspace path and the study root; **New study
workspace** creates the folder, scaffolds the FEED package, adopts the workspace and starts
the planner in one step. The deliverable workspaces are one registry,
[`agents/deepseek/workspaces.toml`](agents/deepseek/workspaces.toml), enforced by the guard
and the package check.

| Surface | Names | What it exposes |
|---|---|---|
| calculation plugin | `azoth_help`, `azoth_catalogue`, `azoth_spec`, `azoth_intake`, `azoth_calc` | the glossary, an intake review of the supplied evidence, then every registered id through `python -m azoth.harness`; a result carries warnings and provenance, and a dossier adds a sibling intake block |
| flowsheet MCP | `mcp__azoth__*` | the `azoth mcp --flowsheet F` edit commands, and the `azoth://document`, `azoth://diagnostics`, `azoth://report` and `azoth://catalogue` resources |
| skills, hierarchy, pair and teams | the planner hierarchy, `/azoth-hazop`, `/intake` and `/engineer-pair` | the catalog skills: the planner routes each question to a group lead, and a lead to one skill specialist, over the Agent Teams board; the paired engineer presets; a study selects its four roles as the default in the same web roster |

The HAZOP and intake studies are web-profile experiences; the headless one-shot composes
no study roster, so either study is refused there. The default hierarchy runs in both
profiles; headless selects the planner at `agent/created`, and a headless hierarchy
session cannot be resumed. The engineer pair is selected per session in the web app and
runs solo headless. Intake checks the supplied evidence before a calculation: hard gaps
refuse the target and soft gaps are flagged with the data requests that would close them.
The provider routes declared in `harness.toml` are mounted for Settings → Models and the
model selector. A route with
no API key advertises no models: on a web start with no key Settings → Models is the place
to connect one, and the composer stays frozen. Once a key resolves, that provider's default
model is selected automatically and the composer opens. `--provider` is the headless route
and default; a web
launch always starts with none. `--model` needs `--provider`; `--base-url` remains the
escape to an OpenAI-compatible gateway or open-weight endpoint. `--permission-mode` is required: `read-only` allows calculations and in-memory
flowsheet edits but refuses file writes. The full interface —
modes, flags, provider keys, the bridge's JSON envelopes and the check report — is
[the DeepSeek Harness chapter](docs/src/agentic/harness.md).

The harness's worked output is in [`case-studies/`](case-studies/README.md): AZ-FEED-08, the
notebook-08 offshore-debottlenecking FEED follow-on, and AZ-FEED-09, the notebook-09 blue
hydrogen FEED follow-on with a solved 111.30 MW SMR + CCS basis and an independent 10-node
HAZOP. Both carry equipment, materials, manhours, cost, drawings, reports and a project plan;
their READMEs record the prompts and sessions.

## Inherent safety

The worst thing this library can do is not crash. It is **return a wrong number that looks
reasonable** — a value plausible enough to go into a design, with nothing about it saying
it was never computed from anything. That is the hazard, and the design removes it rather
than adding a layer to contain it, which is the preference process safety has for a
chemistry that cannot run away over a relief valve that catches it.

- **Failures are loud, and they name the input.** Every error is typed and carries the
  offending field, because "calculation failed" is not actionable. A two-phase stream has
  no one density, so asking for one is refused rather than answered with phase 0's. A
  flash that converged onto the feed reports `beta` absent rather than zero.
- **A partial function is total, or refused.** `sqrt`, `ln`, `powf` with a non-integral
  exponent and `/` are each undefined somewhere, and `f64` returns a number there anyway.
  A kernel that evaluates one without establishing its domain fails *silently*, so it is
  not allowed to. `NaN`, zero and `null` are values with meanings here, not gaps.
- **Nothing is completed from a similar substance.** A name the data cannot answer is an
  error rather than a default, and a coefficient nobody chose is an error rather than a
  plausible number. Inventing data is the one thing a calculation may not do.
- **A keycard is refused at the door.** It declares which data its holder is entitled to
  use; a section, parameter or unit the reader does not know is refused when the card is
  *loaded* rather than when it is finally used, because a value nothing reads is data that
  looks in use and is not. The type is sealed — its parse state is private, with no default
  constructor — so a card cannot exist without having passed every refusal.
- **Two implementations, mirrored, and compared.** Because both are complete, neither can
  cover for the other, so the cross-implementation tests run with `AZOTH_REQUIRE_RUST=1`:
  a missing extension is a hard failure rather than a quiet fallback, because a suite that
  stays green on the Python path while the Rust one is absent is a guarantee that has
  evaporated.
- **A formal layer underneath, and a gate on it.** A quantity's dimension and the
  arithmetic over it are meant to be a proved construction, so a dimension that does not
  compose fails rather than converting. What reaches Lean today is the dimension group, the
  85-unit vocabulary, the fractional-power conventions, the raw-to-normalised derivative,
  the first-order sensitivity of a solution and the keycard's non-amplification — each
  behind an axiom gate that fails the build on a `sorry`, including one inside a vendored
  dependency. **The physics kernels are measured, not proved**, and
  [the chapter](docs/src/safety.md) states the boundary in full.

Porting against an oracle found this class of defect in *the oracle*, which is the argument
for the checks rather than for the port:

| Found in NeqSim | |
|---|---|
| `getHID` multiplies the ideal-gas enthalpy of formation by zero, so the term is absent from both sides of every comparison | [#3991](https://github.com/equinor/neqsim/issues/3991) |
| a zero-filled vapour-pressure row is given a synthetic curve from its normal boiling point, in the wrong unit | [#3994](https://github.com/equinor/neqsim/issues/3994) |
| `performGibbsMinimization` performs no minimization, and logs that it completed | [#3993](https://github.com/equinor/neqsim/issues/3993) |
| the parachor dispatch tests exact class names, so `ComponentSrkCPAMM` reads the plain `PARACHOR` column | [#3990](https://github.com/equinor/neqsim/issues/3990) |

Each is filed upstream and found by azoth's own tests rather than by trusting provenance.
The rule that keeps that honest is that a divergence is a finding to *explain*, starting
from the assumption that azoth is the one that is wrong — and one of these turned out not
to reproduce in situ, with the correction on the issue.

## Standalone

The Rust implementation has no Python dependency. The keycard is a value a caller passes
rather than a global in force, so a Rust-native caller supplies their own authority instead
of inheriting a Python session's, and the unit-operation and executor layers compose into
large or many concurrent simulations. There is a CLI. Being a standalone simulator is the aim
rather than the status: port coverage is incomplete, everything ported ships `unverified`,
and the book's front door says [use at your own
risk](docs/src/index.md#use-at-your-own-risk) about the cited fitting coefficients.

## Install

**On PyPI as `azoth-engine`.** Python 3.12 or later:

```bash
pip install azoth-engine
```

Wheels are published for Linux (x86_64 and aarch64), macOS (Intel and Apple silicon) and
Windows; any other platform builds from the sdist, which needs `maturin` and a Rust toolchain.
Every release is signed with cosign keyless signing, and the signature bundles are attached
to the [GitHub release](https://github.com/PatrickMockridge/azoth/releases).

The distribution name is `azoth-engine` because `azoth` is taken on PyPI; `import azoth`
is what the package has always been and is unchanged by it.

Worked examples live in [`notebooks/`](notebooks/README.md): nine executed notebooks from a
single Reynolds number through a phase envelope and a flowsheet with a recycle to the batch API
and pandas, a three-part field-development study from the concept screen to the ten-year
debottleneck, and a blue hydrogen design basis. They read no repository file and run against the
installed wheel.
[Python scripting and Jupyter](docs/src/using/python.md) explains the API they use.

## Running the tests

One gate, scoped to what the diff reaches, with a wall-clock budget per lane:

| lane | command | budget | what it runs |
|---|---|---|---|
| commit | `python tools/test_scope.py --run` | 5 min | the diff's tests and narrow checks, marked sweeps deselected |
| commit checks | `python tools/test_scope.py --checks-only --run` | 5 min | the diff's narrow checks only, no tests (seconds in practice) |
| push | `python tools/test_scope.py --lane push --run` | 15 min | as CI runs it, with the five unconditional jobs |
| close-out | `python tools/test_scope.py --lane tranche --run` | 20 min | the push set, each reached sweep narrowed to the selected ids |
| nightly | CI only (`--lane nightly` prints it) | 60 min | the whole tree |

`--checks-only` is the commit lane's checks without the tests; it never runs the five flat CI
jobs, which are the push lane's. `--estimate` prints the minutes before they are spent, and
every `--run` prints them first.
**The budgets are ceilings: `--max-minutes` may only lower one** — a wide diff is the
tranche lane or CI. A push or tranche lane refuses a dirty tree: commit the slice, run its
lane, and report the result. No heavy command runs longer than 30 minutes. The Rust
extension is built with `maturin develop`; `AZOTH_REQUIRE_RUST=1` makes a run without it an
error rather than a silent Python-only pass. **Do not run `pytest python/tests`**: it is the
nightly's, and the guard refuses it. Heavy commands run under `tools/gated.sh` (12 GiB, no
swap).

## Quick start

```python
import azoth

q = azoth.ureg.Quantity

r = azoth.hydraulics.darcy_weisbach(
    0.02, q(100.0, "m"), q(0.1, "m"), q(998.0, "kg/m**3"), q(1.5, "m/s")
)
r.dp  # 22455.0 pascal
```

Units cross the API as `pint` quantities; a bare number where a length is expected raises
`UnitMismatchError`.

## The book

The full catalog — 164 calculations and 403 models, each with its equation, source, valid
range and a worked example — is in [the book](docs/src/index.md), generated from the same
spec files as the code.

## Entry points

- **Use the library** — [the book front door](docs/src/index.md).
- **Find a calculation** — [`agents/index.toml`](agents/index.toml) is the complete index of
  every id with its purpose, verification status, group and covering skills;
  [Choosing a calculation](docs/src/agentic/choosing-a-calculation.md) maps a plant situation
  to a family.
- **Run the agentic layer** — `python tools/launch_dsh.py --check`, then
  [the DeepSeek Harness chapter](docs/src/agentic/harness.md); [`agents/README.md`](agents/README.md)
  and [`agents/deepseek/README.md`](agents/deepseek/README.md) hold the setup and both teams.
- **Build on the agentic layer** — [`CLAUDE.md`](CLAUDE.md) and [`AGENTS.md`](AGENTS.md).
- **Read a case study** — [`case-studies/README.md`](case-studies/README.md) indexes the
  DeepSeek Harness FEED study built on notebook 08.

## Licence

Code is **AGPL-3.0-or-later**; documentation and data are **CC-BY-4.0**. See
[`LICENSE`](LICENSE) and [`LICENSE-CC-BY-4.0`](LICENSE-CC-BY-4.0).

# HAZOP orchestrator

One of the three compositions: four roles chaining the `safety` and `process` skills
through the
HAZOP pipeline `guideword → deviation → cause → consequence → safeguard`, specified
in [`docs/src/agentic/orchestration.md`](../../docs/src/agentic/orchestration.md).

Roles, and the skills each chains:

- **chair** — runs the node-and-guideword pass; sequences the other roles and
  carries no method of its own.
- **process** — `azoth-relief-load-screening`, `azoth-depressurization-screening`,
  `azoth-psv-orifice-screening`, and the rest of the `process/` catalog.
- **safety** — `azoth-safety-function-coverage-screening`,
  `azoth-vacuum-collapse-screening`, `azoth-flare-radiation-screening`, and the
  rest of the `safety/` catalog.
- **scribe** — `azoth-final-report-writing-style` and `azoth-prose-english`, to
  render the worksheet.

The worksheet is the serialisation of the run — `@hazop` — so a run re-entered
with `*` is the same run.

Runnable through `tools/launch_dsh.py web --permission-mode read-only --study hazop`:
the chair is the root preset, the
three roles are subagent presets, and [`agents/deepseek/skills/azoth-hazop.md`](../deepseek/skills/azoth-hazop.md)
carries the procedure. The runtime is a dev preview; this file fixes the agent, and the
runtime executes it.

Setup: [`agents/README.md`](../README.md) and [`agents/deepseek/README.md`](../deepseek/README.md).

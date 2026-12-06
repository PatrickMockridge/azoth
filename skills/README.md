# Skills

Skills are self-contained specialisms an agent loads when a task matches. The
standard they follow is the book's [Skills page](../docs/src/agentic/skills.md).

The join from each skill to the calculation ids it covers is generated:
[`agents/index.toml`](../agents/index.toml) lists every id with its purpose, verification
status and covering skills, and `tools/gen_agent_index.py --check` keeps it current.

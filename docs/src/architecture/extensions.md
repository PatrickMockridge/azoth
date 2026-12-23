# Explicit extensions

An explicit azoth extension is a method or surface that is **not** a NeqSim port and
**not** a registered azoth calculation. The port law in
[`AGENTS.md`](../../../AGENTS.md) allows one only when it is approved and recorded, and
the record is a machine-readable file under `specs/extensions/`. Each record names the
extension's methods, limits, implementation surfaces, evidence and provenance carriers.

The register is not a place to create a calculation id. A registered calculation still
needs a spec, a NeqSim source and the two-language implementation the rest of the
library uses. An extension that develops into a port leaves this register and follows
the port path instead.

## Register

| Extension | Record | Scope | Status |
|---|---|---|---|
| `azoth.closure` | [`closure.toml`](../../../specs/extensions/closure.toml) | closure declaration, degree-of-freedom audit, certificate, damped Newton solver, active-set continuation and implicit sensitivity | accepted explicit extension; not a port and not a registered calculation |
| `azoth.reactions.electrolyte_contract` | [`electrolyte_contract.toml`](../../../specs/extensions/electrolyte_contract.toml) | first closure case study: fixed-phase reactive-electrolyte TP equilibrium and trial-phase stability | accepted explicit extension; first implemented slice only, with later directions and the full trace brine refused |

The plant-data and P&ID methods recorded in the
[#198–#200 provenance review](./provenance-review-198-200.md) are also explicit
application extensions; their records live with their code in
`python/src/azoth/plant_data/provenance.py` and the review's extension register.

## Enforcement

Every certificate from `azoth-closure` carries the `azoth.closure` provenance block, and
the reactive-electrolyte results carry the `azoth.reactions.electrolyte_contract`
block in both languages. `tools/check_extensions.py` refuses a record missing its
status, methods, limits or evidence, a named registered calculation without a spec, or
an implementation path that is missing, and it refuses a Python extension implementation
that imports a private reference kernel outside its declared reference route. It also
refuses a public EOS extension surface that no record declares.

The closure layer is stated in [the closure contract](../calculus/closure.md). The
reactive-electrolyte case is stated in
[the reactive-electrolyte state contract](./reactive-electrolyte-contract.md).

*Status: **checked** — the two records validate and both implementations carry their
provenance blocks; the checker is run by `spec-validate` and the scoped commit lane.*

*Enforcement: check — `tools/check_extensions.py` holds the register, the provenance carriers and the declared reference route; `python/tests/test_check_extensions.py` holds the refusals.*

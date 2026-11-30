# q-os pump demo

A small, honest handoff. One engineering study is built into an `azoth.qos` packet, a
q-os room reads the packet's chat lines, and a second peer re-hashes the packet and the
referenced r-gen bundle. The room is the coordination layer; azoth is the worker; r-gen is
the claims system.

The pump screen itself is in [`brief.md`](brief.md) and [`report.md`](report.md): water at
20 °C, 100 m³/h, 30 m head, 75 % efficiency, one sensitivity at 60 %. The study descriptor
[`study.toml`](study.toml) numbers three obligations, three claims, two work items and four
messages. The r-gen bundle under `rgen/antoine` is a scalar vapor-pressure cross-check, not
the pump calculation.

The committed r-gen bundle was built from a dirty tree, so its traceability score is 3.
Regenerate it from a clean commit if you want the full score:

```sh
python -m azoth.rgen bundle \
  --calc eos.antoine_vapor_pressure \
  --inputs <the antoine inputs> \
  --out case-studies/qos-pump/rgen/antoine \
  --project azoth-qos-pump --jurisdiction demo
```

## Build and verify

```sh
python -m azoth.qos packet \
  --study case-studies/qos-pump/study.toml \
  --out artifacts/qos/qos-pump \
  --qos-commit <the q-os commit you will use>

python -m azoth.qos verify \
  --packet artifacts/qos/qos-pump \
  --rgen antoine=case-studies/qos-pump/rgen/antoine
```

`verify` must be given the bundle path because the packet records the study-relative path,
not an absolute one. A packet moved to another machine keeps its hashes; the bundle path is
the operator's to supply.

## Post to a room

Use the operator's own q-os checkout. Pin its commit; the packet records it but does not
check it.

```sh
export QOS_ROOM='<cap:room:... or app URL>'
while IFS= read -r line; do
  node scripts/qos-cli.mjs --room "$QOS_ROOM" --name "qos-pump" -m "$line"
done < artifacts/qos/qos-pump/payloads/chat.txt
```

Do not commit the room capability. The packet refuses `cap:` anywhere in its input, and the
CLI has no room flag.

Have a second peer run `verify` and post the manifest's `packet_hash` in chat. The room sees
the same hash, or it does not.

## What the room does next

The checker can challenge a claim by posting a `challenge` message; the originator answers
with a new calculation and a rebuilt packet. A q-os scribe may publish a lemma or an anchor
through q-os's own commands. The packet does neither, and its `limits.json` records
`qos_lemma: not_published` and `qos_anchor: not_published` until a receipt exists.

An r-gen deploy on a local rholo devnet is optional. If an operator deploys the referenced
bundle and records the receipt, `on_chain` changes only in a new packet or in the receipt
record; this packet still says `not_checked`.

## What this shows

- every claim names its card and EOS, and a calculation claim cannot omit them;
- the scope coverage and the two signatures are in the packet, not only in chat;
- the packet and the r-gen bundle are hash-verifiable by a second peer;
- the room can coordinate work without q-os learning a new task or claim event.

## What this does not show

No automatic validation, no q-os authority, no chain guarantee, no identity verification and
no improved engineering result. The screen is screening evidence; NPSH, cavitation, the pump
curve and the driver are not checked.

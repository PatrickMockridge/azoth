# The q-os bridge

QuantumOS (q-os) is a peer-to-peer room for group decisions. A room is held by a
`cap:room:` capability, its peers exchange `{kind: "chat"}` envelopes over WebRTC, and its
durable records are the `qos.event/1` journal's own events: a poll, a ballot, a lemma, an
optional anchor to a rholo deploy. q-os has no task, assignment, result, claim or sign-off
event, no server-side room history, and no public room API. Its agents are ordinary room
members that post chat.

`azoth.qos` turns an engineering study into a packet a room can read. It is a **producer of
documents**, not a q-os client: it has no dependency on q-os, opens no socket, starts no
peer, writes no chain and never receives a room capability. The room operator posts the chat
lines and decides whether to publish a lemma or an anchor.

The packet is a verification record, not a project diary. It states what the checker signed,
what an r-gen bundle's bytes say, and what nobody checked.

## The mapping

| azoth study | q-os |
|---|---|
| the brief, the numbered obligations and their evidence | the claims a room discusses |
| the originator's and checker's signatures | recorded assertions in the sign-off messages |
| the work items and messages | chat text, one `qos-relay/1` envelope per message |
| the r-gen bundle's document hashes | a reference, not a q-os claim |
| the packet's own document hashes | the record a second peer can re-hash |

q-os's `lemma` and `anchor` are its own events. The packet writes neither: a lemma needs a
poll's exact canonical `recordHash` and an anchor must match that lemma. The operator or the
room scribe publishes those; the packet only records that it did not.

## Documents and hashes

A packet is a directory with `documents/`, `payloads/`, `manifest.json` and `inputs.json`.
Eight documents form a DAG, each naming its parent by name and hash:

```
study -> brief -> scope -> claims -> rgen-refs -> limits -> coordination -> signatures
```

The bytes of each document are exactly the bytes its hash names. The hash is BLAKE2b-256,
the r-gen bridge's convention; q-os's own event hashes are SHA-256 and the two are named
rather than compared. `packet_hash` is the BLAKE2b-256 of the document graph, so a chat line
can carry it without hashing the payload that carries the chat. The environment record —
azoth version, Python, platform, checkout or wheel, and the q-os commit — is in the manifest
and outside the hashed graph, because a compiled extension and a platform string are not
what the study claims.

A calculation claim **must** name its `card`, its `eos` and whether it is the `base` case or
a `sensitivity`. The rich-gas first pass is why: a fluent statement that does not name the
card is not a claim a checker can reproduce. A claim with no evidence is refused. A `signed`
study needs `prepared_by` and `checked_by`, every obligation `PASS` or `DISPENSED`, and both
names declared as roles.

`limits.json` carries what is and is not verified, one level at a time:

| level | values |
|---|---|
| `packet` | `verified_by_azoth_qos` or `unverified` |
| `rgen_bundle` | `verified_bytes`, `absent` or `unverified` |
| `rgen_claim` | `not_checked` or `receipt_supplied` |
| `on_chain` | `not_checked` or `receipt_supplied` |
| `qos_lemma` | `not_published` or `receipt_supplied` |
| `qos_anchor` | `not_published` or `receipt_supplied` |
| `identity_verified` | `true` only when someone verified an identity; azoth never does |

A verified packet is not a verified claim. The packet re-hashes its own bytes and the
referenced r-gen bundles; it does not check a claim's semantics, deploy a bundle, read a
chain, publish a q-os event or verify an identity.

## The r-gen split

`azoth.qos` reads an r-gen bundle by path, re-hashes its seven documents, its three payloads
and its parent-ordered anchors, and records metadata and hashes only. It does not embed the
bundle, import r-gen or sign anything. The r-gen harness remains the thing that checks the
claim semantics and the deployer keys; the chain remains the thing that says a claim is
anchored.

The rich-gas phase calculation takes a component list, and `azoth.rgen` refuses that input
kind today. A packet that references it would be referencing a bundle that cannot be built;
the demo uses a scalar calculation and labels it a cross-check.

## Chat, not an event

`payloads/chat.jsonl` holds one exact q-os chat envelope per coordination message. The
machine-readable part is `qos-relay/1` inside the chat text: a schema, the packet id, the
packet hash, the message id and kind, its references and its text. `payloads/chat.txt` holds
the same lines for `qos-cli.mjs -m`.

`qos-relay/1` is an application envelope in chat. It is **not** a `qos.event/1` type and the
packet never proposes one. Work-item state is application text; q-os does not track it. No
task, assignment, result, claim or sign-off event is added to q-os.

## Refusals, named

- A calculation claim without `card`, `eos` or `state`, and any claim without evidence.
- A `signed` study without both signatures, a role name that is not declared, or an
  obligation that is neither `PASS` nor `DISPENSED`.
- A path that leaves the study directory.
- A secret-like key or any `cap:` token anywhere in the descriptor. The room capability is
  the operator's bearer secret; there is deliberately no `--room` flag.
- An r-gen bundle whose document, payload or anchor hash does not hold, whose role is
  unknown, or whose calculation is not the declared one.
- A non-empty output directory without `--force`.

## Command

```sh
python -m azoth.qos packet \
  --study case-studies/qos-pump/study.toml \
  --out artifacts/qos/qos-pump \
  --rgen antoine=artifacts/rgen/antoine \
  --qos-commit <q-os commit>

python -m azoth.qos verify \
  --packet artifacts/qos/qos-pump \
  --rgen antoine=artifacts/rgen/antoine
```

`verify` re-hashes a written packet and every referenced r-gen bundle. It prints the levels
and exits non-zero on a problem. It never writes.

## Limits

The packet is a producer, not a room and not a chain. It does not implement WebRTC, hold a
room capability, post a message, publish a lemma or an anchor, sign an r-gen claim, deploy a
contract or read a chain. It records assertions, not cryptographic identities. The demo is
manual and the first q-os-side worker is a separate step.

*Enforcement: check — `python/tests/qos/` holds the packet graph, the canonical hashes, the secret refusal, the r-gen reference check and the renderer to their tests, and `python -m azoth.qos verify` re-hashes a written packet and its referenced r-gen bundle.*

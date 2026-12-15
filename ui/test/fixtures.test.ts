/**
 * The TypeScript mirrors, held to the documents the library actually emits.
 *
 * **This is the gate `gen_stub.py` is for the Python side.** `src/wire/types.ts` is hand-written
 * from the Rust structs, and a hand-written mirror drifts — so the fixtures under `test/fixtures/`
 * are the CLI's own output, and this file reads them as the types. A field renamed in Rust fails
 * here rather than showing up as `undefined` in a widget, which is what the same mistake looks like
 * in a browser.
 *
 * **How to recapture them, exactly** — the commands are the whole pin, because a fixture captured
 * some other way asserts something about a document nobody can reproduce:
 *
 * ```bash
 * cargo run -p azoth-cli -- forms --tools > ui/test/fixtures/catalogue.json
 * cargo run -p azoth-cli -- edit --flowsheet specs/flowsheets/demo.toml \
 *     --command '{"command":"set_position","node":"instance:sep1","x":1234,"y":56}' \
 *     --run --json > ui/test/fixtures/envelope.json
 * cargo run -p azoth-cli -- edit --flowsheet specs/flowsheets/demo.toml \
 *     --command '{"command":"remove_instance","id":"hx1"}' --json > ui/test/fixtures/broken.json
 * ```
 *
 * The edit is a **position**, which is why the assertions below can say that one gesture is in the
 * document *and* in the graph: it is a command that changes the layout and nothing else, so the run
 * it reports is the shipped demo's own.
 *
 * The fixtures are committed, so the check runs with no Rust toolchain and no wasm build — and
 * `currency.test.ts` is what keeps them from becoming a copy of a library that has moved: it asks
 * the module `npm run wasm` just built for the same three documents and compares. It was already
 * stale when that test was written — the catalogue fixture named `mol/s` where the shipped column
 * spec had been corrected to `mol/hr` — and nothing in the tree could see it.
 *
 * **`python tools/gen_ui_fixtures.py` is the recapture**, and it runs the three commands above:
 * the gate can say a fixture is stale and cannot say what to write in its place. `--check` is
 * the same comparison without writing, and `rust-test` runs it so that the job which builds the
 * CLI is the job that says the fixtures are still what it would write.
 */

import { describe, expect, it } from "vitest";

import {
  decodeCatalogue,
  decodeDexpiView,
  decodeEnvelope,
  decodeSafetyEnvelope,
} from "../src/wire/decode";
import brokenJson from "./fixtures/broken.json";
import catalogueJson from "./fixtures/catalogue.json";
import dexpiViewJson from "./fixtures/dexpi-view.json";
import envelopeJson from "./fixtures/envelope.json";
import safetyJson from "./fixtures/safety-envelope.json";
import { controlFor } from "../src/wire/field";

// **Imported, not read, and decoded rather than asserted.** `vite` resolves a JSON import and
// TypeScript infers its shape, so the fixtures need no `@types/node`; and the three below go
// through the same parser a browser runs, which is what makes this file the mirror's gate rather
// than a set of assertions beside one. A cast here would let a fixture the declaration no longer
// describes pass every `expect` below by being `undefined` in the places nobody asserts.
const catalogue = decodeCatalogue(catalogueJson);
const solved = decodeEnvelope(envelopeJson);
const refused = decodeEnvelope(brokenJson);
const safety = decodeSafetyEnvelope(safetyJson);

describe("the catalogue", () => {
  it("is the palette, with a model for all but two and a kernel for all but two", () => {
    // **The two counts move together, and that is the entries that moved them.** Thirty-one of
    // the thirty-three carry a model and a kernel - and `simple_absorber` and
    // `simple_teg_absorber` are the two entries left with neither, refused on measured evidence
    // rather than for want of a port.
    expect(catalogue.unit_ops).toHaveLength(33);
    expect(catalogue.unit_ops.filter((entry) => entry.model !== null)).toHaveLength(31);
    expect(catalogue.unit_ops.filter((entry) => entry.runnable)).toHaveLength(31);
    expect(catalogue.unit_ops.filter((entry) => entry.model === null).map((e) => e.id)).toEqual([
      "unit_ops.simple_absorber",
      "unit_ops.simple_teg_absorber",
    ]);
    expect(catalogue.tools).toHaveLength(20);
  });

  it("carries the standalone calculations, with the table-shaped four refused", () => {
    // **The registry's 164, and the 160 a sheet can draw.** The four with table-shaped inputs or
    // outputs are listed and refused rather than omitted, so a picker can say why they are not
    // available instead of pretending they do not exist.
    const calcs = catalogue.calcs ?? [];
    expect(calcs).toHaveLength(164);
    expect(calcs.filter((entry) => entry.available)).toHaveLength(160);
    expect(
      calcs.filter((entry) => !entry.available).map((entry) => entry.id),
    ).toEqual([
      "hydraulics.crane_k_factors",
      "thermal.incremental_zone_analysis",
      "thermal.shell_and_tube_design",
      "thermal.zone_rating",
    ]);
    for (const entry of calcs) {
      expect(entry.provenance.verification).not.toBe("");
      expect(entry.worked_example, `${entry.id} has no worked example`).toBeTypeOf("object");
      // **The sheet's first two readings.** Every calculation says what it is for, and every
      // field says what it means; a blank one is a blank line on the sheet.
      expect(entry.summary.trim(), `${entry.id} has no summary`).not.toBe("");
      expect(entry.summary.length).toBeLessThanOrEqual(300);
      for (const field of [...entry.inputs, ...entry.outputs]) {
        expect(field.description.trim(), `${entry.id}.${field.name}`).not.toBe("");
      }
      for (const assumption of entry.assumptions) {
        expect(assumption.trim(), `${entry.id} has an empty assumption`).not.toBe("");
      }
    }
    const pump = calcs.find((entry) => entry.id === "hydraulics.pump_power");
    expect(pump?.summary).toContain("Shaft power");
    expect(pump?.inputs.map((input) => input.name)).toEqual(["rho", "q", "H", "eta"]);
    expect(pump?.outputs.map((output) => output.name)).toEqual(["power"]);
    expect(pump?.worked_example.rho).toBe(998);
    // **The UI projection, not the library record.** No visible string may name the upstream
    // implementation; the model id, verification and hashes are the citation the UI keeps.
    expect(JSON.stringify(calcs).toLowerCase()).not.toContain("neqsim");
  });

  it("carries the safety calculations, with a form for every scalar model", () => {
    // **The source path is the family.** Every model whose spec is under `process/safety/` is
    // listed, plus the two relief ids upstream files elsewhere; every scalar-shaped one can run
    // as a scenario, and the bow-tie has its own view.
    const safetyCalcs = catalogue.safety ?? [];
    expect(safetyCalcs).toHaveLength(96);
    expect(new Set(safetyCalcs.map((entry) => entry.family))).toEqual(
      new Set([
        "api14c",
        "barrier",
        "compliance",
        "depressurization",
        "dispersion",
        "envelope",
        "equipmentsafety",
        "esd",
        "fire",
        "firewater",
        "hazid",
        "inventory",
        "leakdetection",
        "opendrain",
        "overpressure",
        "processsafetysystem",
        "qra",
        "release",
        "risk",
        "rupture",
        "safetyassessment",
        "selfheating",
        "vibration",
      ]),
    );
    const native = safetyCalcs.filter((entry) => entry.native);
    expect(native.map((entry) => entry.id)).toEqual([
      "process.acoustic_induced_vibration_screening",
      "process.active_fire_protection_screening",
      "process.bleve",
      "process.bow_tie",
      "process.deluge_nozzle_layout",
      "process.fire_case_relief",
      "process.fire_monitor_coverage",
      "process.fire_water_coverage_assessment",
      "process.gas_blowby",
      "process.gaussian_plume",
      "process.hazardous_area",
      "process.heavy_gas_dispersion",
      "process.inherent_safety",
      "process.jet_fire",
      "process.mdmt",
      "process.nog070_sil_determination",
      "process.overpressure_acceptance",
      "process.pfp_demand",
      "process.pipeline_pressure_protection",
      "process.piping_fiv_gas",
      "process.piping_fiv_liquid",
      "process.pool_fire",
      "process.probit",
      "process.psv_fire_sizing",
      "process.psv_sizing",
      "process.psv_valve",
      "process.pump_deadhead",
      "process.runaway_reaction",
      "process.s001_secondary_pressure_protection",
      "process.safety_instrumented_function",
      "process.toxic_library",
      "process.vce",
    ]);
    expect(native.filter((entry) => entry.form !== undefined)).toHaveLength(31);
    expect(safetyCalcs.find((entry) => entry.id === "process.bow_tie")?.form).toBeUndefined();
    for (const entry of native) {
      expect(entry.purpose.trim(), `${entry.id} has no purpose`).not.toBe("");
      expect(entry.purpose.length).toBeLessThanOrEqual(300);
    }
    const listed = safetyCalcs.filter((entry) => !entry.native);
    expect(listed).toHaveLength(64);
    for (const entry of listed) {
      expect(entry.refusal, `${entry.id} has no refusal`).toBeTruthy();
      expect(entry.form, `${entry.id} has a form but no arm`).toBeUndefined();
    }
    expect(JSON.stringify(safetyCalcs).toLowerCase()).not.toContain("neqsim");
  });

  it("carries the family registry, and every calculation's family is in it", () => {
    // **The registry is the only list of families the workspace draws.** The tabs, the deck
    // copy and the catalogue come from it, so a family missing here disappears from the GUI.
    const families = catalogue.safety_families ?? [];
    const safetyCalcs = catalogue.safety ?? [];
    expect(families).toHaveLength(23);
    expect(new Set(families.map((family) => family.id)).size).toBe(23);
    expect(families.filter((family) => family.deck !== null).map((family) => family.id)).toEqual([
      "depressurization",
      "dispersion",
      "equipmentsafety",
      "fire",
      "firewater",
      "overpressure",
      "processsafetysystem",
      "risk",
      "safetyassessment",
      "vibration",
    ]);
    const declared = new Set(families.map((family) => family.id));
    for (const entry of safetyCalcs) {
      expect(declared.has(entry.family), `${entry.id} has no family row`).toBe(true);
    }
    for (const family of families) {
      expect(
        safetyCalcs.some((entry) => entry.family === family.id),
        `${family.id} has no calculation`,
      ).toBe(true);
      expect(family.label.trim(), family.id).not.toBe("");
      expect(family.blurb.trim(), family.id).not.toBe("");
      if (family.deck === null) {
        continue;
      }
      for (const field of [
        family.deck.tab,
        family.deck.title,
        family.deck.heading,
        family.deck.search,
        family.deck.step,
      ]) {
        expect(field.trim(), family.id).not.toBe("");
      }
    }
    expect(JSON.stringify(families).toLowerCase()).not.toContain("neqsim");
  });

  it("carries the kind a field needs, which is nowhere in the palette", () => {
    const pump = catalogue.unit_ops.find((entry) => entry.id === "unit_ops.pump");
    expect(pump).toBeDefined();
    const pressure = pump?.parameters.find((p) => p.name === "outlet_pressure");
    expect(pressure?.kind).toBe("quantity");
    expect(pressure?.dimension).toBe("pressure");
    expect(pressure?.unit).toBe("Pa");
    expect(pressure?.required).toBe(true);
    expect(controlFor(pressure?.kind ?? "unknown")).toBe("number");

    // **One unmodelled entry declares a parameter**, `unit_ops.simple_teg_absorber`'s
    // `number_of_stages`, and it says `unknown` until its kernel and model land - the same fact
    // `crates/azoth-process/tests/middleware.rs` pins on the form. Every other declared parameter
    // has a kind, so no other widget is chosen by `unknown`.
    const unknown = catalogue.unit_ops.flatMap((entry) =>
      entry.parameters
        .filter((parameter) => parameter.kind === "unknown")
        .map((parameter) => `${entry.id}.${parameter.name}`),
    );
    expect(unknown).toEqual(["unit_ops.simple_teg_absorber.number_of_stages"]);
    expect(
      catalogue.unit_ops
        .filter((entry) => entry.model === null)
        .flatMap((entry) =>
          entry.parameters.map((parameter) => `${entry.id}.${parameter.name}`),
        ),
    ).toEqual(["unit_ops.simple_teg_absorber.number_of_stages"]);
  });

  it("carries a model's bound with the sentence that explains it", () => {
    const pump = catalogue.unit_ops.find((entry) => entry.id === "unit_ops.pump");
    const efficiency = pump?.parameters.find((p) => p.name === "isentropic_efficiency");
    const range = efficiency?.range[0];
    expect(range?.min).toBe(0);
    expect(range?.min_inclusive).toBe(false);
    expect(range?.max).toBe(1);
    expect(range?.max_inclusive).toBe(true);
    expect(range?.rationale).not.toBe("");
  });

  it("says which family each entry was filed under", () => {
    // **The grouping a palette panel draws, and the only place it is stated.** An id is
    // `unit_ops.<leaf>`, so a reader that split the id took the leaf for a family and drew one
    // group called `other` - and `source` is NeqSim's taxonomy rather than this palette's, where
    // `cooler` is a `two_port` entry inside NeqSim's `heatexchanger/` directory.
    const families = new Set(catalogue.unit_ops.map((entry) => entry.family));
    for (const entry of catalogue.unit_ops) {
      expect(entry.family, `${entry.id} names no family`).not.toBeNull();
    }
    expect([...families].sort()).toEqual([
      "column",
      "heat_exchanger",
      "machine",
      "mixer",
      "reactor",
      "separator",
      "two_port",
      "utility",
    ]);
  });

  it("weighs every substance the databank resolves", () => {
    // **The region a composition table needs and no record carries.** A stream's record has the
    // *mixture's* molar mass; turning a mole fraction into a mass fraction needs each substance's,
    // and a front end that guessed one would be using a number the run did not.
    const components = catalogue.components ?? [];
    expect(components.length).toBeGreaterThan(300);
    const byName = new Map(components.map((entry) => [entry.name, entry.molar_mass]));
    // The two the demo is made of, in g/mol: 16.043 and 58.123.
    expect((byName.get("methane") ?? 0) * 1000).toBeCloseTo(16.043, 3);
    expect((byName.get("n-butane") ?? 0) * 1000).toBeCloseTo(58.123, 3);
    // A name the databank does not carry is absent rather than zero - an absent name and a null
    // mass mean the same thing to a caller, and neither is a molar mass of nothing.
    expect(byName.has("unobtainium")).toBe(false);
    for (const entry of components) {
      expect(entry.name).not.toBe("");
      expect(entry.molar_mass === null || entry.molar_mass > 0).toBe(true);
    }
  });

  it("carries every declared unit with its factor, and the sets that choose between them", () => {
    // **The one place a factor is stated to the front end**, and it is the library's own:
    // `si_factor` runs the conversion a calculation runs, and `test_units_cross_library.py` holds
    // every one of them to `pint`. A unit the catalogue omits would be one a display could not
    // convert, so the count is asserted rather than a sample.
    // **Eighty-seven, and two of them a spec may not declare.** Eighty-five are the
    // vocabulary's units; a degree Celsius and a degree Fahrenheit are *display* units, kept in
    // their own table so that `unit.schema.json` - the enum a spec's `unit:` is checked against -
    // does not offer them, and merged into this map because a display looks a unit up by name and
    // does not care which table it came from.
    const units = catalogue.units ?? {};
    expect(Object.keys(units)).toHaveLength(87);
    expect(units["Pa"]).toEqual({ dimension: "pressure", factor: 1, offset: 0 });
    expect(units["psi"]?.dimension).toBe("pressure");
    expect(units["psi"]?.factor).toBeCloseTo(6894.757293168361, 6);
    // The dimension a unit measures is the vocabulary's name for it, which is what a set keys on.
    expect(units["kmol/h"]?.dimension).toBe("molar_flow");
    expect(units["J/(mol*K)"]?.dimension).toBe("molar_heat_capacity");
    // The affine pair: a factor and an offset, and neither is a number the front end wrote.
    expect(units["°C"]).toEqual({
      dimension: "thermodynamic_temperature",
      factor: 1,
      offset: 273.15,
    });
    expect(units["°F"]?.factor).toBeCloseTo(5 / 9, 15);
    expect(units["°F"]?.offset).toBe(459.67);

    const sets = catalogue.unit_sets ?? [];
    expect(sets.map((set) => set.id)).toEqual(["si", "field"]);
    expect(sets.map((set) => set.name)).toEqual(["SI", "Field"]);
    for (const set of sets) {
      // **Seventeen, one per dimension the sets carry**: a scale is a choice between units like
      // any other, so a set names one per dimension - temperature among them, which the display
      // table made possible, and volume, which the scale family's water volume needed.
      expect(Object.keys(set.units)).toHaveLength(17);
      // Every unit a set names is one this catalogue declares, and it measures the dimension it
      // was filed under - otherwise the switcher would offer a unit the display cannot reach.
      for (const [dimension, unit] of Object.entries(set.units)) {
        expect(units[unit]?.dimension, `${set.id}.${dimension} names ${unit}`).toBe(dimension);
      }
    }
    expect(sets[0]?.units["pressure"]).toBe("Pa");
    expect(sets[1]?.units["pressure"]).toBe("psi");
    expect(sets[1]?.units["molar_flow"]).toBe("kmol/h");
    // **Temperature is in both sets now**, which is the change the display table made possible:
    // a kelvin in one, a degree Fahrenheit in the other, and both are units this catalogue
    // declares - one a spec may name and one it may not.
    expect(sets[0]?.units["thermodynamic_temperature"]).toBe("K");
    expect(sets[1]?.units["thermodynamic_temperature"]).toBe("°F");
    // And the dimensions the sets name agree, which the generator gates and this reads.
    expect(Object.keys(sets[0]?.units ?? {}).sort()).toEqual(
      Object.keys(sets[1]?.units ?? {}).sort(),
    );
  });
});

describe("the envelope", () => {
  it("is the graph in the editor's own shape", () => {
    const graph = solved.flowsheet.graph;
    expect(graph.nodes.map((node) => node.id)).toEqual([
      "instance:mix1",
      "instance:p1",
      "instance:hx1",
      "instance:sep1",
      "input:feed_1",
      "product:vapour_product",
    ]);
    expect(graph.edges).toHaveLength(6);

    // A handle's id is the stream's own path, which is what makes a gesture and a value agree.
    const loop = graph.edges.find((edge) => edge.data.kind === "recycle");
    expect(loop?.sourceHandle).toBe("sep1.liquid");
    expect(loop?.data.path).toBe("recycle_1");

    // **A tear carries its own seven settings, and a silence is not a default.** The shipped
    // document states none, so every one is `null` - a panel that showed the class's defaults and
    // wrote them back would turn a silence into a pinned number.
    expect(loop?.data.settings).toEqual({
      flow_tolerance: null,
      composition_tolerance: null,
      temperature_tolerance: null,
      pressure_tolerance: null,
      max_iterations: null,
      minimum_flow: null,
      acceleration_method: null,
    });
    // And a connection has none, which is what makes the field a fact about a tear.
    expect(
      graph.edges.find((edge) => edge.data.kind === "connection")?.data.settings,
    ).toBeUndefined();

    // The feed's record is inline, in the units the schema declares.
    const feed = graph.nodes.find((node) => node.id === "input:feed_1");
    expect(feed?.data.input?.components).toEqual(["methane", "n-butane"]);
    expect(feed?.data.input?.P).toBe(5e5);
  });

  it("carries the session, the paths and the verdict", () => {
    expect(solved.ok).toBe(true);
    expect(solved.dirty).toBe(false);
    expect(solved.run_error).toBeNull();
    expect(solved.diagnostics).toEqual([]);
    expect(solved.session?.converged).toBe(true);
    expect(solved.session?.iterations).toBe(2);
    // The order the next run takes is the class's default, and it is in the envelope so a top bar
    // reads it from the session rather than holding a copy.
    expect(solved.execution_order).toBe("insertion");
    expect(solved.paths).toContain("p1.outlet.P");
    // The position the edit set is in the document *and* in the graph, one value read twice.
    expect(solved.flowsheet.document).toContain("[layout.instances]");
    expect(
      solved.flowsheet.graph.nodes.find((node) => node.id === "instance:sep1")?.position,
    ).toEqual({ x: 1234, y: 56 });
  });

  it("carries what the run computed beside the streams, under the model's own names", () => {
    // **The heater's duty is the number no outlet stream carries**, and it is why the executor
    // had to start publishing results at all: the kernel computed it and the dispatcher dropped it.
    const results = solved.session?.results ?? {};
    expect(Object.keys(results)).toEqual(["hx1"]);
    expect(results.hx1?.outlet_duty).toMatchObject({ unit: "W" });
    // A mixer's whole answer *is* its stream, so it publishes nothing rather than a restatement.
    expect(results).not.toHaveProperty("mix1");
    expect(results).not.toHaveProperty("sep1");
  });

  it("carries the three fields a stream record could not derive", () => {
    // Mass flow and molar mass are the library's own (a component without a molar mass is `null`,
    // which is why the mirror admits it), and the vapour fraction is what the *flash* established -
    // the one field of the three that no record can work out for itself.
    const vapour = solved.session?.streams["sep1.vapour"];
    expect(vapour?.mass_flow?.unit).toBe("kg/s");
    expect(vapour?.molar_mass?.unit).toBe("kg/mol");
    expect(vapour?.vapour_fraction).toBe(1);
    // **And the endpoints are the phase's, not the flash's extrapolated root.** The demo's feed is
    // a gas at 300 K and 5 bar whose Rachford-Rice root converges to `1.9847`; a fraction outside
    // `[0, 1]` is a split that does not exist, and a separator's two outlets are the two endpoints.
    expect(solved.session?.streams["feed_1"]?.vapour_fraction).toBe(1);
    expect(solved.session?.streams["sep1.liquid"]?.vapour_fraction).toBe(0);
  });

  it("carries a diagnostic with a target a canvas can select", () => {
    expect(refused.ok).toBe(false);
    expect(refused.diagnostics.map((diagnostic) => diagnostic.code)).toEqual([
      "underfed_port",
      "underfed_port",
    ]);
    expect(refused.diagnostics[0]?.target).toEqual({
      kind: "handle",
      role: "instance",
      node: "p1",
      port: "outlet",
      index: null,
    });
    expect(refused.diagnostics[0]?.severity).toBe("error");
    expect(refused.diagnostics[0]?.section).toBe("instances");
    expect(refused.diagnostics[0]?.path).toBe("p1.ports.outlet");
    expect(refused.diagnostics[0]?.message).not.toBe("");
  });
});

const dexpiView = decodeDexpiView({ ok: true, view: dexpiViewJson });

describe("the DEXPI view", () => {
  const view = dexpiView.view;

  it("is a Proteus drawing with coverage and a scaffold", () => {
    expect(dexpiView.ok).toBe(true);
    if (view === undefined) {
      throw new Error("the fixture is a view");
    }
    expect(view.format).toBe("proteus");
    expect(view.profile).toBe("plant");
    expect(view.drawing?.origin).toBe("file");
    expect(view.drawing?.groups.length).toBeGreaterThan(0);
    expect(view.counts.groups).toBe(view.drawing?.groups.length);
    expect(view.counts.semantic).toBe(
      view.counts.modelled +
        view.counts.lossy +
        view.counts.ambiguous +
        view.counts.unmapped +
        view.counts.topology +
        view.counts.control,
    );
    expect(view.scaffold?.instances).toBeGreaterThan(0);
    expect(view.objects.some((object) => object.status === "drawing_only")).toBe(true);
  });

  it("carries primitives the canvas knows", () => {
    if (view?.drawing === null || view?.drawing === undefined) {
      throw new Error("the fixture draws something");
    }
    const kinds = new Set(view.drawing.groups.flatMap((group) => group.primitives.map((p) => p.kind)));
    expect(kinds.has("polyline")).toBe(true);
    expect(kinds.has("text")).toBe(true);
  });
});

describe("the safety study", () => {
  it("is the demo's six scenarios and one bow-tie, calculated", () => {
    expect(safety.ok).toBe(true);
    expect(safety.dirty).toBe(false);
    expect(safety.study.scenarios).toHaveLength(6);
    expect(safety.study.bowties).toHaveLength(1);

    const jet = safety.study.scenarios.find((row) => row.id === "jet_fire_1");
    if (jet === null || jet === undefined) {
      throw new Error("the fixture carries the jet fire");
    }
    expect(jet.family).toBe("fire");
    expect(jet.ready).toBe(true);
    expect(jet.stale).toBe(false);
    expect(jet.profile).toHaveLength(6);
    const row = jet.profile.find((entry) => entry.target.magnitude_si === 12_500);
    expect(row?.reached).toBe(true);
    expect(row?.distance?.unit).toBe("m");

    // **One scenario per native family.** Each is the capture state its model's own test uses,
    // so the fixture proves the deck's four new views have a calculated answer to draw.
    const plume = safety.study.scenarios.find((entry) => entry.id === "gaussian_plume_1");
    expect(plume?.family).toBe("dispersion");
    expect(plume?.stale).toBe(false);
    expect(plume?.result?.outputs.concentration).toEqual({
      magnitude_si: 7.40454554561347e-6,
      unit: "kg/m**3",
    });

    const deluge = safety.study.scenarios.find((entry) => entry.id === "deluge_1");
    expect(deluge?.family).toBe("firewater");
    expect(deluge?.result?.outputs.nozzle_count).toBe(57);
    expect(deluge?.result?.outputs.governing_criterion).toBe("coverage");

    const psv = safety.study.scenarios.find((entry) => entry.id === "psv_1");
    expect(psv?.family).toBe("overpressure");
    expect(psv?.result?.outputs.recommended_orifice).toBe("H");
    expect(psv?.result?.outputs.required_area_in2).toBeCloseTo(0.731611778659271, 12);

    const sif = safety.study.scenarios.find((entry) => entry.id === "sif_1");
    expect(sif?.family).toBe("risk");
    expect(sif?.result?.outputs.risk_reduction_factor).toBe(200);
    expect(sif?.result?.outputs.required_sil).toBe(3);
  });

  it("carries the bow-tie's derived RRF and its projection", () => {
    const bowtie = safety.study.bowties[0];
    if (bowtie === undefined) {
      throw new Error("the fixture carries the bow-tie");
    }
    expect(bowtie.id).toBe("bt_separator_release");
    expect(bowtie.counts).toEqual({
      threats: 2,
      prevention_barriers: 1,
      mitigation_barriers: 1,
      consequences: 2,
    });
    expect(bowtie.derived?.total_rrf).toBeCloseTo(100, 9);
    expect(bowtie.derived?.max_severity).toBe(5);
    expect(bowtie.graph.nodes).toHaveLength(7);
    expect(bowtie.graph.edges).toHaveLength(6);
    expect(bowtie.barriers.find((barrier) => barrier.id === "mb_emergency_response")?.side).toBe(
      "mitigation",
    );
    expect(
      safety.study.layout?.bowties["bt_separator_release"]?.top_event,
    ).toEqual([480, 120]);
  });

  it("says where each field sits, in a document a save writes", () => {
    expect(safety.study.document).toContain('id = "safety_study_1"');
    expect(safety.study.document).toContain("[[bowties]]");
  });
});

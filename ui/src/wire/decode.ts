/**
 * The boundary as a parse.
 *
 * **Every document that crosses the wire is decoded, and none is cast.** `client.ts` and `http.ts`
 * hand this module what the library wrote — a `JSON.parse` result, or the wasm module's own
 * string — and take back a value of the type the rest of the editor dereferences. A cast asserts
 * the shape; a parse *finds out*, and when it is wrong it says which path was wrong and what it
 * wanted there. The difference is what a field renamed in Rust looks like: a cast produces
 * `undefined` in a widget three files away, and a parse names the field at the boundary it crossed.
 *
 * **This module is the other half of the mirror.** `types.ts` is hand-written from the Rust structs
 * and this file is what `test/fixtures.test.ts` checks it against: the CLI's own documents are
 * decoded by the same code a browser runs, so a shape the declaration stopped matching fails the
 * test rather than the reader.
 *
 * **Where it stops, and why.** It decodes every shape a panel *addresses* — the envelope's top
 * level, the graph and its handles, a diagnostic and the target it marks, a stream record and its
 * quantities, a form with its ports and parameters. It does not descend into the four things the
 * library declares open: a diagnostic's `detail`, a node's `parameters`, a tool's `input_schema`
 * and a unit op's published result are `Record<string, unknown>` by declaration, and a shape fixed
 * here would be a second opinion about them rather than a reading of one.
 *
 * ui-ok-file: this module is the decoder the cast rule exempts — a cast inside a checked function is
 * the whole technique of parsing an untyped document, and the exemption is this file and no other.
 */

import type {
  CalcForm,
  CalcInput,
  CalcOutput,
  CalcProvenance,
  CalcWarning,
  Catalogue,
  CoverageCounts,
  CoverageStatus,
  DexpiDiagnostic,
  DexpiExport,
  DexpiView,
  DexpiViewResponse,
  Diagnostic,
  Drawing,
  DrawingColor,
  DrawingGroup,
  DrawingPoint,
  DrawingPrimitive,
  DrawingStroke,
  ObjectCoverage,
  Scaffold,
  Envelope,
  ExecutionOrder,
  Form,
  FormField,
  FormParameter,
  FormPort,
  FormRange,
  Graph,
  GraphEdge,
  GraphNode,
  Handle,
  InputRecord,
  Instrument,
  InstrumentRange,
  Kind,
  NodeData,
  Ports,
  Position,
  ProvenanceRecord,
  Quantity,
  RecycleSettings,
  Residuals,
  Role,
  SafetyBarrierView,
  SafetyBowtieLayout,
  SafetyBowtieView,
  SafetyCalculation,
  SafetyConsequenceView,
  SafetyCounts,
  SafetyDeck,
  SafetyDerived,
  SafetyDiagnostic,
  SafetyEnvelope,
  SafetyFamily,
  SafetyFunction,
  SafetyGraph,
  SafetyGraphEdge,
  SafetyGraphNode,
  SafetyLayout,
  SafetyNodeData,
  SafetyProfileRow,
  SafetyScenarioView,
  SafetyThreatView,
  SessionReport,
  Severity,
  Sheet,
  SheetBook,
  SheetDiagnostic,
  SheetEnvelope,
  SheetResult,
  SheetValue,
  StreamRecord,
  Target,
  TearRecord,
  UnitProvenance,
} from "./types";
import type {
  PnidBubble,
  PnidCatalogue,
  PnidDexpiExport,
  PnidDrawing,
  PnidDxfExport,
  PnidEnvelope,
  PnidMark,
  PnidNote,
  PnidOffPage,
  PnidOutcome,
  PnidPoint,
  PnidPort,
  PnidPrimitive,
  PnidRect,
  PnidSignal,
  PnidTrip,
  PnidValveBubble,
} from "./types";

/** What crossed was not the shape the declaration says, and this says which path was wrong. */
export class WireError extends Error {
  constructor(
    readonly path: string,
    readonly wanted: string,
    readonly got: unknown,
  ) {
    super(`${path}: wanted ${wanted}, and the library wrote ${describe(got)}`);
    this.name = "WireError";
  }
}

function describe(value: unknown): string {
  if (value === undefined) {
    // The shape a *renamed* field takes, and the one worth saying plainly: the field is not there.
    return "nothing at all";
  }
  if (value === null) {
    return "null";
  }
  if (Array.isArray(value)) {
    return "an array";
  }
  if (typeof value === "object") {
    return "an object";
  }
  return `${typeof value} ${JSON.stringify(value)}`;
}

function fail(path: string, wanted: string, got: unknown): never {
  throw new WireError(path, wanted, got);
}

function obj(value: unknown, path: string): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    fail(path, "an object", value);
  }
  return value as Record<string, unknown>;
}

function str(value: unknown, path: string): string {
  return typeof value === "string" ? value : fail(path, "a string", value);
}

function num(value: unknown, path: string): number {
  return typeof value === "number" ? value : fail(path, "a number", value);
}

function bool(value: unknown, path: string): boolean {
  return typeof value === "boolean" ? value : fail(path, "a boolean", value);
}

function list<T>(value: unknown, path: string, item: (v: unknown, p: string) => T): T[] {
  if (!Array.isArray(value)) {
    fail(path, "an array", value);
  }
  return value.map((entry, index) => item(entry, `${path}[${index}]`));
}

function nullable<T>(
  value: unknown,
  path: string,
  some: (v: unknown, p: string) => T,
): T | null {
  return value === null || value === undefined ? null : some(value, path);
}

/** One of a closed set of strings, which is how an enum crosses. */
function oneOf<T extends string>(value: unknown, path: string, allowed: readonly T[]): T {
  const found = str(value, path);
  const match = allowed.find((entry) => entry === found);
  return match ?? fail(path, `one of ${allowed.join(", ")}`, value);
}

/** A map whose keys are the document's, and whose values are a shape. */
function mapOf<T>(
  value: unknown,
  path: string,
  each: (v: unknown, p: string) => T,
): Record<string, T> {
  const entries = Object.entries(obj(value, path));
  const built: Record<string, T> = {};
  for (const [key, entry] of entries) {
    built[key] = each(entry, `${path}.${key}`);
  }
  return built;
}

const ROLES = ["instance", "input", "product", "instrument"] as const;
const SEVERITIES = ["error", "warning"] as const;
const ORDERS = ["insertion", "topological"] as const;
const MULTIPLICITIES = ["one", "many"] as const;
const KINDS = [
  "quantity",
  "vector",
  "boolean",
  "enum",
  "string",
  "components",
  "matrix",
  "fitting_list",
  "record_list",
  "vector_string",
  "unknown",
] as const;

const role = (value: unknown, path: string): Role => oneOf(value, path, ROLES);
const severity = (value: unknown, path: string): Severity => oneOf(value, path, SEVERITIES);

/**
 * The role a node id names, or `null` when it names none of the three.
 *
 * **The parse `nodes.ts` used to cast.** `{role}:{name}` is a projection's convention and not a
 * guarantee about the string, so a reader that asserted the role would invent a command for a node
 * the projection did not make. Returning `null` is the same answer the switch's `default` gives,
 * arrived at by reading rather than by asserting.
 */
export function asRole(value: string): Role | null {
  return ROLES.find((entry) => entry === value) ?? null;
}

/**
 * The order a control names, or `null`.
 *
 * **A `<select>`'s value is a `string`**, and the two options are the class's two orders — so this
 * is where that becomes a fact rather than an assertion. `null` cannot arrive from a control whose
 * options are these two; a reader that says so is one an option added later cannot silently pass.
 */
export function asExecutionOrder(value: string): ExecutionOrder | null {
  return ORDERS.find((entry) => entry === value) ?? null;
}

/**
 * An edge's own data, re-read from what xyflow holds.
 *
 * **A re-read and not an assertion.** xyflow types an edge's `data` as `Record<string, unknown>`
 * — it carries the object and does not know its shape — so a consumer that wants the projection's
 * fields either asserts them back or reads them. This reads them: an edge the projection did not
 * make is `null`, which is a thing a canvas can drop rather than a field that arrives `undefined`.
 */
export function asEdgeData(value: unknown): GraphEdge["data"] | null {
  try {
    return edgeData(value);
  } catch {
    return null;
  }
}

/** Whether a value is a scalar with a unit, which is what the codec writes and nothing else. */
export function isQuantity(value: unknown): value is Quantity {
  return (
    typeof fieldOf(value, "magnitude_si") === "number" &&
    typeof fieldOf(value, "unit") === "string"
  );
}

function position(value: unknown, path: string): Position {
  const raw = obj(value, path);
  return { x: num(raw.x, `${path}.x`), y: num(raw.y, `${path}.y`) };
}

function quantity(value: unknown, path: string): Quantity {
  const raw = obj(value, path);
  return {
    magnitude_si: num(raw.magnitude_si, `${path}.magnitude_si`),
    unit: str(raw.unit, `${path}.unit`),
  };
}

function handle(value: unknown, path: string): Handle {
  const raw = obj(value, path);
  return {
    name: str(raw.name, `${path}.name`),
    multiplicity: oneOf(raw.multiplicity, `${path}.multiplicity`, MULTIPLICITIES),
    handles: list(raw.handles, `${path}.handles`, str),
  };
}

function ports(value: unknown, path: string): Ports {
  const raw = obj(value, path);
  return {
    inlets: list(raw.inlets, `${path}.inlets`, handle),
    outlets: list(raw.outlets, `${path}.outlets`, handle),
  };
}

function inputRecord(value: unknown, path: string): InputRecord {
  const raw = obj(value, path);
  return {
    components: list(raw.components, `${path}.components`, str),
    n: num(raw.n, `${path}.n`),
    z: list(raw.z, `${path}.z`, num),
    P: num(raw.P, `${path}.P`),
    T: num(raw.T, `${path}.T`),
  };
}

function instrumentRange(value: unknown, path: string): InstrumentRange {
  const raw = obj(value, path);
  return {
    min: num(raw.min, `${path}.min`),
    max: num(raw.max, `${path}.max`),
    unit: str(raw.unit, `${path}.unit`),
  };
}

function safetyFunction(value: unknown, path: string): SafetyFunction {
  const raw = obj(value, path);
  const safety: SafetyFunction = {
    function: str(raw.function, `${path}.function`),
    sil: num(raw.sil, `${path}.sil`),
  };
  if (raw.voting !== undefined) {
    safety.voting = str(raw.voting, `${path}.voting`);
  }
  if (raw.safe_state !== undefined) {
    safety.safe_state = str(raw.safe_state, `${path}.safe_state`);
  }
  if (raw.proof_test_hours !== undefined) {
    safety.proof_test_hours = num(raw.proof_test_hours, `${path}.proof_test_hours`);
  }
  if (raw.closure_seconds !== undefined) {
    safety.closure_seconds = num(raw.closure_seconds, `${path}.closure_seconds`);
  }
  return safety;
}

function instrument(value: unknown, path: string): Instrument {
  const raw = obj(value, path);
  const record: Instrument = {
    id: str(raw.id, `${path}.id`),
    function: str(raw.function, `${path}.function`),
  };
  for (const field of ["service", "loop_number", "measures", "actuates"] as const) {
    if (raw[field] !== undefined) {
      record[field] = str(raw[field], `${path}.${field}`);
    }
  }
  if (raw.location !== undefined) {
    record.location = oneOf(raw.location, `${path}.location`, [
      "field",
      "panel",
      "central",
    ] as const);
  }
  if (raw.range !== undefined) {
    record.range = instrumentRange(raw.range, `${path}.range`);
  }
  if (raw.safety !== undefined) {
    record.safety = safetyFunction(raw.safety, `${path}.safety`);
  }
  return record;
}

function nodeData(value: unknown, path: string): NodeData {
  const raw = obj(value, path);
  const data: NodeData = { name: str(raw.name, `${path}.name`) };
  if (raw.unit !== undefined) {
    data.unit = str(raw.unit, `${path}.unit`);
  }
  if (raw.unit_name !== undefined) {
    data.unit_name = str(raw.unit_name, `${path}.unit_name`);
  }
  if (raw.ports !== undefined) {
    data.ports = ports(raw.ports, `${path}.ports`);
  }
  if (raw.input !== undefined) {
    data.input = inputRecord(raw.input, `${path}.input`);
  }
  if (raw.instrument !== undefined) {
    data.instrument = instrument(raw.instrument, `${path}.instrument`);
  }
  // `parameters` is the library's to shape and this layer's to carry: a document states whatever
  // its own spec declares, so the values are objects by check and opaque by declaration.
  if (raw.parameters !== undefined) {
    data.parameters = obj(raw.parameters, `${path}.parameters`);
  }
  return data;
}

function graphNode(value: unknown, path: string): GraphNode {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    type: oneOf(raw.type, `${path}.type`, ["unit_op", "stream", "instrument"] as const),
    role: role(raw.role, `${path}.role`),
    position: position(raw.position, `${path}.position`),
    data: nodeData(raw.data, `${path}.data`),
  };
}

function recycleSettings(value: unknown, path: string): RecycleSettings {
  const raw = obj(value, path);
  const measured = [
    "flow_tolerance",
    "composition_tolerance",
    "temperature_tolerance",
    "pressure_tolerance",
    "max_iterations",
    "minimum_flow",
  ] as const satisfies readonly (keyof RecycleSettings)[];
  const settings = {
    acceleration_method: nullable(raw.acceleration_method, `${path}.acceleration_method`, str),
  } as RecycleSettings;
  for (const field of measured) {
    settings[field] = nullable(raw[field], `${path}.${field}`, num);
  }
  return settings;
}

function edgeData(value: unknown, path = "an edge's data"): GraphEdge["data"] {
  const raw = obj(value, path);
  const data: GraphEdge["data"] = {
    kind: oneOf(raw.kind, `${path}.kind`, ["connection", "recycle", "signal"] as const),
    from: str(raw.from, `${path}.from`),
    to: str(raw.to, `${path}.to`),
    path: str(raw.path, `${path}.path`),
  };
  if (raw.settings !== undefined) {
    data.settings = recycleSettings(raw.settings, `${path}.settings`);
  }
  if (raw.signal_kind !== undefined) {
    data.signal_kind = str(raw.signal_kind, `${path}.signal_kind`);
  }
  return data;
}

function graphEdge(value: unknown, path: string): GraphEdge {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    source: str(raw.source, `${path}.source`),
    sourceHandle: str(raw.sourceHandle, `${path}.sourceHandle`),
    target: str(raw.target, `${path}.target`),
    targetHandle: str(raw.targetHandle, `${path}.targetHandle`),
    data: edgeData(raw.data, `${path}.data`),
  };
}

function graph(value: unknown, path: string): Graph {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    nodes: list(raw.nodes, `${path}.nodes`, graphNode),
    edges: list(raw.edges, `${path}.edges`, graphEdge),
  };
}

function target(value: unknown, path: string): Target {
  const raw = obj(value, path);
  const kind = str(raw.kind, `${path}.kind`);
  switch (kind) {
    case "node":
      return { kind, role: role(raw.role, `${path}.role`), id: str(raw.id, `${path}.id`) };
    case "handle":
      return {
        kind,
        role: role(raw.role, `${path}.role`),
        node: str(raw.node, `${path}.node`),
        port: str(raw.port, `${path}.port`),
        index: nullable(raw.index, `${path}.index`, num),
      };
    case "parameter":
      return {
        kind,
        node: str(raw.node, `${path}.node`),
        name: str(raw.name, `${path}.name`),
      };
    case "edge":
      return { kind, from: str(raw.from, `${path}.from`), to: str(raw.to, `${path}.to`) };
    case "endpoint":
      return { kind, endpoint: str(raw.endpoint, `${path}.endpoint`) };
    case "palette":
      return {
        kind,
        id: str(raw.id, `${path}.id`),
        port: nullable(raw.port, `${path}.port`, str),
        parameter: nullable(raw.parameter, `${path}.parameter`, str),
        field: nullable(raw.field, `${path}.field`, str),
      };
    case "document":
      return { kind };
    default:
      return fail(path, "a target kind a canvas can mark", value);
  }
}

function diagnostic(value: unknown, path: string): Diagnostic {
  const raw = obj(value, path);
  return {
    code: str(raw.code, `${path}.code`),
    severity: severity(raw.severity, `${path}.severity`),
    section: str(raw.section, `${path}.section`),
    path: str(raw.path, `${path}.path`),
    target: target(raw.target, `${path}.target`),
    message: str(raw.message, `${path}.message`),
    detail: obj(raw.detail, `${path}.detail`),
  };
}

function streamRecord(value: unknown, path: string): StreamRecord {
  const raw = obj(value, path);
  return {
    n: quantity(raw.n, `${path}.n`),
    z: list(raw.z, `${path}.z`, num),
    P: quantity(raw.P, `${path}.P`),
    T: quantity(raw.T, `${path}.T`),
    h: quantity(raw.h, `${path}.h`),
    mass_flow: nullable(raw.mass_flow, `${path}.mass_flow`, quantity),
    molar_mass: nullable(raw.molar_mass, `${path}.molar_mass`, quantity),
    vapour_fraction: nullable(raw.vapour_fraction, `${path}.vapour_fraction`, num),
  };
}

function residuals(value: unknown, path: string): Residuals {
  const raw = obj(value, path);
  return {
    flow: num(raw.flow, `${path}.flow`),
    composition: num(raw.composition, `${path}.composition`),
    temperature: num(raw.temperature, `${path}.temperature`),
    pressure: num(raw.pressure, `${path}.pressure`),
  };
}

function tearRecord(value: unknown, path: string): TearRecord {
  const raw = obj(value, path);
  return {
    stream: str(raw.stream, `${path}.stream`),
    iterations: num(raw.iterations, `${path}.iterations`),
    solved: bool(raw.solved, `${path}.solved`),
    active: bool(raw.active, `${path}.active`),
    residuals: nullable(raw.residuals, `${path}.residuals`, residuals),
  };
}

function sessionReport(value: unknown, path: string): SessionReport {
  const raw = obj(value, path);
  return {
    flowsheet: str(raw.flowsheet, `${path}.flowsheet`),
    converged: bool(raw.converged, `${path}.converged`),
    iterations: num(raw.iterations, `${path}.iterations`),
    streams: mapOf(raw.streams, `${path}.streams`, streamRecord),
    // **The one shape this file refuses to fix**, because the library does not: a published result
    // is whatever the operation's own model declares, and enumerating it here would be a table per
    // unit operation on the wrong side of the boundary.
    results: mapOf(raw.results, `${path}.results`, (entry, at) => obj(entry, at)),
    tears: list(raw.tears, `${path}.tears`, tearRecord),
  };
}

function unitProvenance(value: unknown, path: string): UnitProvenance {
  const raw = obj(value, path);
  // **Every key read, and none of them optional.** The library writes `null` where it has
  // nothing to say rather than leaving the key out, so a decoder that accepted a missing one
  // would be accepting a shape this server does not emit - and a front end switching on
  // `verification` would then be reading `undefined` where the schema promises a value.
  return {
    instance: str(raw.instance, `${path}.instance`),
    unit: str(raw.unit, `${path}.unit`),
    model: nullable(raw.model, `${path}.model`, str),
    source: nullable(raw.source, `${path}.source`, str),
    runnable: bool(raw.runnable, `${path}.runnable`),
    refusal: nullable(raw.refusal, `${path}.refusal`, str),
    spec_sha256: nullable(raw.spec_sha256, `${path}.spec_sha256`, str),
    rust_sha256: nullable(raw.rust_sha256, `${path}.rust_sha256`, str),
    verification: nullable(raw.verification, `${path}.verification`, str),
  };
}

function provenance(value: unknown, path: string): ProvenanceRecord {
  const raw = obj(value, path);
  return {
    library: str(raw.library, `${path}.library`),
    version: str(raw.version, `${path}.version`),
    keycard: str(raw.keycard, `${path}.keycard`),
    units: list(raw.units, `${path}.units`, unitProvenance),
  };
}

/** Everything one call answers with. The parse `client.ts` and `http.ts` both end at. */
export function decodeEnvelope(value: unknown): Envelope {
  const path = "the envelope";
  const raw = obj(value, path);
  const flowsheet = obj(raw.flowsheet, `${path}.flowsheet`);
  return {
    ok: bool(raw.ok, `${path}.ok`),
    dirty: bool(raw.dirty, `${path}.dirty`),
    execution_order: oneOf<ExecutionOrder>(
      raw.execution_order,
      `${path}.execution_order`,
      ORDERS,
    ),
    flowsheet: {
      id: str(flowsheet.id, `${path}.flowsheet.id`),
      name: str(flowsheet.name, `${path}.flowsheet.name`),
      document: str(flowsheet.document, `${path}.flowsheet.document`),
      graph: graph(flowsheet.graph, `${path}.flowsheet.graph`),
    },
    diagnostics: list(raw.diagnostics, `${path}.diagnostics`, diagnostic),
    paths: list(raw.paths, `${path}.paths`, str),
    session: nullable(raw.session, `${path}.session`, sessionReport),
    run_error: nullable(raw.run_error, `${path}.run_error`, str),
    provenance: provenance(raw.provenance, `${path}.provenance`),
  };
}

function formField(value: unknown, path: string): FormField {
  const raw = obj(value, path);
  return {
    name: str(raw.name, `${path}.name`),
    dimension: str(raw.dimension, `${path}.dimension`),
    shape: oneOf(raw.shape, `${path}.shape`, ["scalar", "vector"] as const),
  };
}

function formPort(value: unknown, path: string): FormPort {
  const raw = obj(value, path);
  return {
    name: str(raw.name, `${path}.name`),
    direction: oneOf(raw.direction, `${path}.direction`, ["in", "out"] as const),
    multiplicity: oneOf(raw.multiplicity, `${path}.multiplicity`, MULTIPLICITIES),
    fields: list(raw.fields, `${path}.fields`, formField),
  };
}

function formRange(value: unknown, path: string): FormRange {
  const raw = obj(value, path);
  return {
    min: nullable(raw.min, `${path}.min`, num),
    min_inclusive: bool(raw.min_inclusive, `${path}.min_inclusive`),
    max: nullable(raw.max, `${path}.max`, num),
    max_inclusive: bool(raw.max_inclusive, `${path}.max_inclusive`),
    equals: nullable(raw.equals, `${path}.equals`, num),
    band: oneOf(raw.band, `${path}.band`, ["outside", "inside"] as const),
    severity: severity(raw.severity, `${path}.severity`),
    code: str(raw.code, `${path}.code`),
    rationale: str(raw.rationale, `${path}.rationale`),
  };
}

function formParameter(value: unknown, path: string): FormParameter {
  const raw = obj(value, path);
  return {
    name: str(raw.name, `${path}.name`),
    kind: oneOf<Kind>(raw.kind, `${path}.kind`, KINDS),
    required: bool(raw.required, `${path}.required`),
    unit: nullable(raw.unit, `${path}.unit`, str),
    dimension: nullable(raw.dimension, `${path}.dimension`, str),
    values: list(raw.values, `${path}.values`, str),
    description: str(raw.description, `${path}.description`),
    range: list(raw.range, `${path}.range`, formRange),
  };
}

function form(value: unknown, path: string): Form {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    source: nullable(raw.source, `${path}.source`, str),
    model: nullable(raw.model, `${path}.model`, str),
    family: nullable(raw.family, `${path}.family`, str),
    runnable: bool(raw.runnable, `${path}.runnable`),
    refusal: nullable(raw.refusal, `${path}.refusal`, str),
    ports: list(raw.ports, `${path}.ports`, formPort),
    parameters: list(raw.parameters, `${path}.parameters`, formParameter),
    outputs: list(raw.outputs, `${path}.outputs`, calcOutput),
    unmodelled_ranges: list(raw.unmodelled_ranges, `${path}.unmodelled_ranges`, str),
  };
}

/** The scalar an input or a worked example carries. */
function exampleValue(value: unknown, path: string): number | boolean | string {
  if (typeof value === "number" || typeof value === "boolean" || typeof value === "string") {
    return value;
  }
  return fail(path, "a number, a flag or a name", value);
}

function calcInput(value: unknown, path: string): CalcInput {
  const raw = obj(value, path);
  return {
    ...formParameter(value, path),
    default:
      raw.default === null || raw.default === undefined
        ? null
        : exampleValue(raw.default, `${path}.default`),
  };
}

function calcOutput(value: unknown, path: string): CalcOutput {
  const raw = obj(value, path);
  return {
    name: str(raw.name, `${path}.name`),
    kind: oneOf(raw.kind, `${path}.kind`, KINDS),
    unit: nullable(raw.unit, `${path}.unit`, str),
    dimension: nullable(raw.dimension, `${path}.dimension`, str),
    values: list(raw.values, `${path}.values`, str),
    description: str(raw.description, `${path}.description`),
    optional: bool(raw.optional, `${path}.optional`),
  };
}

function calcProvenance(value: unknown, path: string): CalcProvenance {
  const raw = obj(value, path);
  return {
    verification: str(raw.verification, `${path}.verification`),
    spec_sha256: nullable(raw.spec_sha256, `${path}.spec_sha256`, str),
    rust_sha256: nullable(raw.rust_sha256, `${path}.rust_sha256`, str),
    python_sha256: nullable(raw.python_sha256, `${path}.python_sha256`, str),
    tests_active: num(raw.tests_active, `${path}.tests_active`),
    tests_skipped: num(raw.tests_skipped, `${path}.tests_skipped`),
    validation_cases: num(raw.validation_cases, `${path}.validation_cases`),
  };
}

function calcForm(value: unknown, path: string): CalcForm {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    summary: str(raw.summary, `${path}.summary`),
    namespace: str(raw.namespace, `${path}.namespace`),
    available: bool(raw.available, `${path}.available`),
    refusal: nullable(raw.refusal, `${path}.refusal`, str),
    equation: nullable(raw.equation, `${path}.equation`, str),
    assumptions: list(raw.assumptions, `${path}.assumptions`, str),
    references: list(raw.references, `${path}.references`, str),
    inputs: list(raw.inputs, `${path}.inputs`, calcInput),
    outputs: list(raw.outputs, `${path}.outputs`, calcOutput),
    worked_example: mapOf(raw.worked_example, `${path}.worked_example`, exampleValue),
    provenance: calcProvenance(raw.provenance, `${path}.provenance`),
  };
}

function calcWarning(value: unknown, path: string): CalcWarning {
  const raw = obj(value, path);
  return {
    code: str(raw.code, `${path}.code`),
    message: str(raw.message, `${path}.message`),
    field: nullable(raw.field, `${path}.field`, str),
  };
}

/** One output: a quantity object, or a native name/flag/number/vector. */
function sheetValue(value: unknown, path: string): SheetValue {
  if (typeof value === "number" || typeof value === "boolean" || typeof value === "string") {
    return value;
  }
  if (Array.isArray(value)) {
    return list(value, path, num);
  }
  return quantity(value, path);
}

function sheetResult(value: unknown, path: string): SheetResult {
  const raw = obj(value, path);
  return {
    outputs: mapOf(raw.outputs, `${path}.outputs`, sheetValue),
    warnings: list(raw.warnings, `${path}.warnings`, calcWarning),
  };
}

function sheetDiagnostic(value: unknown, path: string): SheetDiagnostic {
  const raw = obj(value, path);
  return {
    code: str(raw.code, `${path}.code`),
    message: str(raw.message, `${path}.message`),
    field: nullable(raw.field, `${path}.field`, str),
  };
}

function sheet(value: unknown, path: string): Sheet {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    calculation: str(raw.calculation, `${path}.calculation`),
    inputs: mapOf(raw.inputs, `${path}.inputs`, exampleValue),
    ready: bool(raw.ready, `${path}.ready`),
    missing: list(raw.missing, `${path}.missing`, str),
    stale: bool(raw.stale, `${path}.stale`),
    result: nullable(raw.result, `${path}.result`, sheetResult),
    error: nullable(raw.error, `${path}.error`, calcError),
    diagnostics: list(raw.diagnostics, `${path}.diagnostics`, sheetDiagnostic),
  };
}

function sheetBook(value: unknown, path: string): SheetBook {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    document: str(raw.document, `${path}.document`),
    sheets: list(raw.sheets, `${path}.sheets`, sheet),
  };
}

/** One call's answer from the calculation-sheet workspace. */
export function decodeSheetEnvelope(value: unknown): SheetEnvelope {
  const path = "the sheet envelope";
  const raw = obj(value, path);
  return {
    ok: bool(raw.ok, `${path}.ok`),
    dirty: bool(raw.dirty, `${path}.dirty`),
    book: sheetBook(raw.book, `${path}.book`),
  };
}

function safetyCalculation(value: unknown, path: string): SafetyCalculation {
  const raw = obj(value, path);
  const calculation: SafetyCalculation = {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    family: str(raw.family, `${path}.family`),
    sub_interface: nullable(raw.sub_interface, `${path}.sub_interface`, str),
    purpose: str(raw.purpose, `${path}.purpose`),
    native: bool(raw.native, `${path}.native`),
    refusal: nullable(raw.refusal, `${path}.refusal`, str),
  };
  // The form is the calculation book's own shape, and absent on entries a scenario cannot run.
  if (raw.form !== undefined && raw.form !== null) {
    calculation.form = calcForm(raw.form, `${path}.form`);
  }
  return calculation;
}

function safetyDeck(value: unknown, path: string): SafetyDeck {
  const raw = obj(value, path);
  return {
    tab: str(raw.tab, `${path}.tab`),
    title: str(raw.title, `${path}.title`),
    heading: str(raw.heading, `${path}.heading`),
    search: str(raw.search, `${path}.search`),
    step: str(raw.step, `${path}.step`),
  };
}

function safetyFamily(value: unknown, path: string): SafetyFamily {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    label: str(raw.label, `${path}.label`),
    blurb: str(raw.blurb, `${path}.blurb`),
    deck: nullable(raw.deck, `${path}.deck`, safetyDeck),
  };
}

function safetyDiagnostic(value: unknown, path: string): SafetyDiagnostic {
  const raw = obj(value, path);
  return {
    code: str(raw.code, `${path}.code`),
    severity: oneOf(raw.severity, `${path}.severity`, ["error", "warning"] as const),
    message: str(raw.message, `${path}.message`),
    field: nullable(raw.field, `${path}.field`, str),
  };
}

function calcError(value: unknown, path: string): { message: string; field: string | null } {
  const raw = obj(value, path);
  return {
    message: str(raw.message, `${path}.message`),
    field: nullable(raw.field, `${path}.field`, str),
  };
}

function safetyProfileRow(value: unknown, path: string): SafetyProfileRow {
  const raw = obj(value, path);
  return {
    target: quantity(raw.target, `${path}.target`),
    distance: nullable(raw.distance, `${path}.distance`, quantity),
    reached: bool(raw.reached, `${path}.reached`),
  };
}

function safetyScenario(value: unknown, path: string): SafetyScenarioView {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    calculation: str(raw.calculation, `${path}.calculation`),
    family: nullable(raw.family, `${path}.family`, str),
    purpose: nullable(raw.purpose, `${path}.purpose`, str),
    inputs: mapOf(raw.inputs, `${path}.inputs`, exampleValue),
    ready: bool(raw.ready, `${path}.ready`),
    missing: list(raw.missing, `${path}.missing`, str),
    stale: bool(raw.stale, `${path}.stale`),
    result: nullable(raw.result, `${path}.result`, sheetResult),
    error: nullable(raw.error, `${path}.error`, calcError),
    diagnostics: list(raw.diagnostics, `${path}.diagnostics`, safetyDiagnostic),
    profile: list(raw.profile, `${path}.profile`, safetyProfileRow),
  };
}

function safetyThreat(value: unknown, path: string): SafetyThreatView {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    label: str(raw.label, `${path}.label`),
    frequency: num(raw.frequency, `${path}.frequency`),
    active: bool(raw.active, `${path}.active`),
  };
}

function safetyBarrier(value: unknown, path: string): SafetyBarrierView {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    label: str(raw.label, `${path}.label`),
    pfd: num(raw.pfd, `${path}.pfd`),
    barrier_type: str(raw.barrier_type, `${path}.barrier_type`),
    functional: bool(raw.functional, `${path}.functional`),
    side: oneOf(raw.side, `${path}.side`, ["prevention", "mitigation"] as const),
  };
}

function safetyConsequence(value: unknown, path: string): SafetyConsequenceView {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    label: str(raw.label, `${path}.label`),
    severity: num(raw.severity, `${path}.severity`),
    scenario: nullable(raw.scenario, `${path}.scenario`, str),
    scenario_name: nullable(raw.scenario_name, `${path}.scenario_name`, str),
    scenario_ready: nullable(raw.scenario_ready, `${path}.scenario_ready`, bool),
  };
}

function safetyCounts(value: unknown, path: string): SafetyCounts {
  const raw = obj(value, path);
  return {
    threats: num(raw.threats, `${path}.threats`),
    prevention_barriers: num(raw.prevention_barriers, `${path}.prevention_barriers`),
    mitigation_barriers: num(raw.mitigation_barriers, `${path}.mitigation_barriers`),
    consequences: num(raw.consequences, `${path}.consequences`),
  };
}

function safetyDerived(value: unknown, path: string): SafetyDerived {
  const raw = obj(value, path);
  return {
    unmitigated_frequency_per_year: nullable(
      raw.unmitigated_frequency_per_year,
      `${path}.unmitigated_frequency_per_year`,
      num,
    ),
    mitigated_frequency_per_year: nullable(
      raw.mitigated_frequency_per_year,
      `${path}.mitigated_frequency_per_year`,
      num,
    ),
    total_rrf: nullable(raw.total_rrf, `${path}.total_rrf`, num),
    max_severity: nullable(raw.max_severity, `${path}.max_severity`, num),
  };
}

function safetyNodeData(value: unknown, path: string): SafetyNodeData {
  const raw = obj(value, path);
  const data: SafetyNodeData = { label: str(raw.label, `${path}.label`) };
  if (raw.frequency !== undefined) {
    data.frequency = num(raw.frequency, `${path}.frequency`);
  }
  if (raw.active !== undefined) {
    data.active = bool(raw.active, `${path}.active`);
  }
  if (raw.pfd !== undefined) {
    data.pfd = num(raw.pfd, `${path}.pfd`);
  }
  if (raw.barrier_type !== undefined) {
    data.barrier_type = str(raw.barrier_type, `${path}.barrier_type`);
  }
  if (raw.functional !== undefined) {
    data.functional = bool(raw.functional, `${path}.functional`);
  }
  if (raw.side !== undefined) {
    data.side = str(raw.side, `${path}.side`);
  }
  if (raw.severity !== undefined) {
    data.severity = num(raw.severity, `${path}.severity`);
  }
  if (raw.scenario !== undefined) {
    data.scenario = nullable(raw.scenario, `${path}.scenario`, str);
  }
  return data;
}

function safetyNode(value: unknown, path: string): SafetyGraphNode {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    type: oneOf(raw.type, `${path}.type`, [
      "threat",
      "barrier",
      "top_event",
      "consequence",
    ] as const),
    role: str(raw.role, `${path}.role`),
    position: position(raw.position, `${path}.position`),
    data: safetyNodeData(raw.data, `${path}.data`),
  };
}

function safetyEdge(value: unknown, path: string): SafetyGraphEdge {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    source: str(raw.source, `${path}.source`),
    target: str(raw.target, `${path}.target`),
  };
}

function safetyGraph(value: unknown, path: string): SafetyGraph {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    nodes: list(raw.nodes, `${path}.nodes`, safetyNode),
    edges: list(raw.edges, `${path}.edges`, safetyEdge),
  };
}

function safetyBowtie(value: unknown, path: string): SafetyBowtieView {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    name: str(raw.name, `${path}.name`),
    top_event: str(raw.top_event, `${path}.top_event`),
    threats: list(raw.threats, `${path}.threats`, safetyThreat),
    barriers: list(raw.barriers, `${path}.barriers`, safetyBarrier),
    consequences: list(raw.consequences, `${path}.consequences`, safetyConsequence),
    counts: safetyCounts(raw.counts, `${path}.counts`),
    derived: nullable(raw.derived, `${path}.derived`, safetyDerived),
    graph: safetyGraph(raw.graph, `${path}.graph`),
    ready: bool(raw.ready, `${path}.ready`),
    stale: bool(raw.stale, `${path}.stale`),
    result: nullable(raw.result, `${path}.result`, sheetResult),
    error: nullable(raw.error, `${path}.error`, calcError),
    diagnostics: list(raw.diagnostics, `${path}.diagnostics`, safetyDiagnostic),
  };
}

/** One node position, as the document's layout states it. */
function pair(value: unknown, path: string): [number, number] {
  const values = list(value, path, num);
  if (values.length !== 2) {
    return fail(path, "a pair of numbers", value);
  }
  return [values[0]!, values[1]!];
}

function safetyBowtieLayout(value: unknown, path: string): SafetyBowtieLayout {
  const raw = obj(value, path);
  const layout: SafetyBowtieLayout = {};
  if (raw.top_event !== undefined) {
    layout.top_event = pair(raw.top_event, `${path}.top_event`);
  }
  if (raw.threats !== undefined) {
    layout.threats = mapOf(raw.threats, `${path}.threats`, pair);
  }
  if (raw.barriers !== undefined) {
    layout.barriers = mapOf(raw.barriers, `${path}.barriers`, pair);
  }
  if (raw.consequences !== undefined) {
    layout.consequences = mapOf(raw.consequences, `${path}.consequences`, pair);
  }
  return layout;
}

function safetyLayout(value: unknown, path: string): SafetyLayout {
  const raw = obj(value, path);
  return {
    bowties: mapOf(raw.bowties ?? {}, `${path}.bowties`, safetyBowtieLayout),
  };
}

/** One call's answer from the safety-study workspace. */
export function decodeSafetyEnvelope(value: unknown): SafetyEnvelope {
  const path = "the safety envelope";
  const raw = obj(value, path);
  const study = obj(raw.study, `${path}.study`);
  return {
    ok: bool(raw.ok, `${path}.ok`),
    dirty: bool(raw.dirty, `${path}.dirty`),
    study: {
      id: str(study.id, `${path}.study.id`),
      name: str(study.name, `${path}.study.name`),
      document: str(study.document, `${path}.study.document`),
      scenarios: list(study.scenarios, `${path}.study.scenarios`, safetyScenario),
      bowties: list(study.bowties, `${path}.study.bowties`, safetyBowtie),
      layout: nullable(study.layout, `${path}.study.layout`, safetyLayout),
    },
  };
}

/** The palette, the units and the components: what a front end asks the *library* for. */
export function decodeCatalogue(value: unknown): Catalogue {
  const path = "the catalogue";
  const raw = obj(value, path);
  const units = nullable(raw.units, `${path}.units`, (entry, at) =>
    mapOf(entry, at, (unit, unitPath) => {
      const declaration = obj(unit, unitPath);
      return {
        dimension: nullable(declaration.dimension, `${unitPath}.dimension`, str),
        factor: nullable(declaration.factor, `${unitPath}.factor`, num),
        offset: nullable(declaration.offset, `${unitPath}.offset`, num),
      };
    }),
  );
  const unitSets = nullable(raw.unit_sets, `${path}.unit_sets`, (entry, at) =>
    list(entry, at, (set, setPath) => {
      const declaration = obj(set, setPath);
      return {
        id: str(declaration.id, `${setPath}.id`),
        name: str(declaration.name, `${setPath}.name`),
        units: mapOf(declaration.units, `${setPath}.units`, str),
      };
    }),
  );
  const components = nullable(raw.components, `${path}.components`, (entry, at) =>
    list(entry, at, (component, componentPath) => {
      const declaration = obj(component, componentPath);
      return {
        name: str(declaration.name, `${componentPath}.name`),
        molar_mass: nullable(declaration.molar_mass, `${componentPath}.molar_mass`, num),
      };
    }),
  );
  const tools = nullable(raw.tools, `${path}.tools`, (entry, at) =>
    list(entry, at, (tool, toolPath) => {
      const declaration = obj(tool, toolPath);
      return {
        name: str(declaration.name, `${toolPath}.name`),
        description: str(declaration.description, `${toolPath}.description`),
        // A tool's JSON Schema is the agent's contract, carried and not read here.
        input_schema: obj(declaration.input_schema, `${toolPath}.input_schema`),
      };
    }),
  );
  const calcs = nullable(raw.calcs, `${path}.calcs`, (entry, at) =>
    list(entry, at, calcForm),
  );
  const safety = nullable(raw.safety, `${path}.safety`, (entry, at) =>
    list(entry, at, safetyCalculation),
  );
  const safetyFamilies = nullable(raw.safety_families, `${path}.safety_families`, (entry, at) =>
    list(entry, at, safetyFamily),
  );
  const catalogue: Catalogue = {
    unit_ops: list(raw.unit_ops, `${path}.unit_ops`, form),
  };
  if (calcs !== null) {
    catalogue.calcs = calcs;
  }
  if (safety !== null) {
    catalogue.safety = safety;
  }
  if (safetyFamilies !== null) {
    catalogue.safety_families = safetyFamilies;
  }
  if (units !== null) {
    catalogue.units = units;
  }
  if (unitSets !== null) {
    catalogue.unit_sets = unitSets;
  }
  if (components !== null) {
    catalogue.components = components;
  }
  if (tools !== null) {
    catalogue.tools = tools;
  }
  return catalogue;
}

/** One named field of an object, where the field is all that is wanted and not the shape. */
export function fieldOf(value: unknown, name: string): unknown {
  if (typeof value !== "object" || value === null) {
    return undefined;
  }
  return (value as Record<string, unknown>)[name];
}

/** One of the module's answers, which crosses as a string. */
function parse<T>(json: string, decode: (value: unknown) => T): T {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    throw new WireError("the module's answer", "a JSON document", json.slice(0, 60));
  }
  return decode(value);
}

export const parseEnvelope = (json: string): Envelope => parse(json, decodeEnvelope);
export const parseCatalogue = (json: string): Catalogue => parse(json, decodeCatalogue);
export const parseSheetEnvelope = (json: string): SheetEnvelope =>
  parse(json, decodeSheetEnvelope);
export const parseSafetyEnvelope = (json: string): SafetyEnvelope =>
  parse(json, decodeSafetyEnvelope);
export const parseDexpiView = (json: string): DexpiViewResponse =>
  parse(json, decodeDexpiView);
export const parseDexpiExport = (json: string): DexpiExport =>
  parse(json, decodeDexpiExport);

const PNID_SIDES = ["west", "east", "north", "south"] as const;
const PNID_FILLS = ["white", "stroke"] as const;
const PNID_ANCHORS = ["start", "middle", "end"] as const;

function pnidPoint(value: unknown, path: string): PnidPoint {
  const raw = obj(value, path);
  return { x: num(raw.x, `${path}.x`), y: num(raw.y, `${path}.y`) };
}

function pnidRect(value: unknown, path: string): PnidRect {
  const raw = obj(value, path);
  return {
    min_x: num(raw.min_x, `${path}.min_x`),
    min_y: num(raw.min_y, `${path}.min_y`),
    max_x: num(raw.max_x, `${path}.max_x`),
    max_y: num(raw.max_y, `${path}.max_y`),
  };
}

function pnidPrimitive(value: unknown, path: string): PnidPrimitive {
  const raw = obj(value, path);
  const kind = str(raw.kind, `${path}.kind`);
  switch (kind) {
    case "polyline":
      return {
        kind,
        points: list(raw.points, `${path}.points`, pnidPoint),
        width: num(raw.width, `${path}.width`),
        fill: nullable(raw.fill, `${path}.fill`, (entry, at) =>
          oneOf(entry, at, PNID_FILLS),
        ),
      };
    case "circle":
      return {
        kind,
        center: pnidPoint(raw.center, `${path}.center`),
        radius: num(raw.radius, `${path}.radius`),
        width: num(raw.width, `${path}.width`),
        fill: nullable(raw.fill, `${path}.fill`, (entry, at) =>
          oneOf(entry, at, PNID_FILLS),
        ),
      };
    case "arc":
      return {
        kind,
        center: pnidPoint(raw.center, `${path}.center`),
        radius: num(raw.radius, `${path}.radius`),
        start: num(raw.start, `${path}.start`),
        end: num(raw.end, `${path}.end`),
        width: num(raw.width, `${path}.width`),
      };
    case "text":
      return {
        kind,
        at: pnidPoint(raw.at, `${path}.at`),
        text: str(raw.text, `${path}.text`),
        height: num(raw.height, `${path}.height`),
        rotation: num(raw.rotation, `${path}.rotation`),
        anchor: oneOf(raw.anchor, `${path}.anchor`, PNID_ANCHORS),
        bold: bool(raw.bold, `${path}.bold`),
      };
    default:
      return fail(`${path}.kind`, "a p&id primitive kind", kind);
  }
}

function pnidPort(value: unknown, path: string): PnidPort {
  const raw = obj(value, path);
  return {
    name: str(raw.name, `${path}.name`),
    side: oneOf(raw.side, `${path}.side`, PNID_SIDES),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    angle: num(raw.angle, `${path}.angle`),
    nozzle_id: str(raw.nozzle_id, `${path}.nozzle_id`),
    nozzle_class: nullable(raw.nozzle_class, `${path}.nozzle_class`, str),
    sub_tag: nullable(raw.sub_tag, `${path}.sub_tag`, str),
  };
}

function pnidOffPage(value: unknown, path: string): PnidOffPage {
  const raw = obj(value, path);
  return {
    number: nullable(raw.number, `${path}.number`, str),
    ref_drawing: nullable(raw.ref_drawing, `${path}.ref_drawing`, str),
    ref_connector: nullable(raw.ref_connector, `${path}.ref_connector`, str),
    ref_item: nullable(raw.ref_item, `${path}.ref_item`, str),
    linked_persistent: nullable(raw.linked_persistent, `${path}.linked_persistent`, str),
  };
}

function pnidItem(value: unknown, path: string) {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    dexpi_class: str(raw.dexpi_class, `${path}.dexpi_class`),
    kind: str(raw.kind, `${path}.kind`),
    tag: nullable(raw.tag, `${path}.tag`, str),
    attrs: mapOf(raw.attrs, `${path}.attrs`, str),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    rotation: num(raw.rotation, `${path}.rotation`),
    mirrored: bool(raw.mirrored, `${path}.mirrored`),
    bbox: pnidRect(raw.bbox, `${path}.bbox`),
    hit: pnidRect(raw.hit, `${path}.hit`),
    ports: list(raw.ports, `${path}.ports`, pnidPort),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
    off_page: nullable(raw.off_page, `${path}.off_page`, pnidOffPage),
  };
}

function pnidPipe(value: unknown, path: string) {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    from_item: str(raw.from_item, `${path}.from_item`),
    from_port: str(raw.from_port, `${path}.from_port`),
    to_item: str(raw.to_item, `${path}.to_item`),
    to_port: str(raw.to_port, `${path}.to_port`),
    line_number: nullable(raw.line_number, `${path}.line_number`, str),
    fluid_code: nullable(raw.fluid_code, `${path}.fluid_code`, str),
    route: list(raw.route, `${path}.route`, pnidPoint),
    jumps: list(raw.jumps, `${path}.jumps`, pnidPoint),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
    pinned: bool(raw.pinned, `${path}.pinned`),
  };
}

function pnidMark(value: unknown, path: string): PnidMark {
  const raw = obj(value, path);
  return {
    kind: str(raw.kind, `${path}.kind`),
    symbol: str(raw.symbol, `${path}.symbol`),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    angle: num(raw.angle, `${path}.angle`),
    primary: bool(raw.primary, `${path}.primary`),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
  };
}

function pnidBubble(value: unknown, path: string): PnidBubble {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    tag: str(raw.tag, `${path}.tag`),
    first: str(raw.first, `${path}.first`),
    succ: str(raw.succ, `${path}.succ`),
    kind: str(raw.kind, `${path}.kind`),
    location: str(raw.location, `${path}.location`),
    voting: nullable(raw.voting, `${path}.voting`, str),
    sil: nullable(raw.sil, `${path}.sil`, str),
    attached_to: nullable(raw.attached_to, `${path}.attached_to`, str),
    attached_port: nullable(raw.attached_port, `${path}.attached_port`, str),
    signal_to: nullable(raw.signal_to, `${path}.signal_to`, str),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    bounds: pnidRect(raw.bounds, `${path}.bounds`),
    vote_box: nullable(raw.vote_box, `${path}.vote_box`, pnidRect),
    vote_stem: nullable(raw.vote_stem, `${path}.vote_stem`, (stem, at) => {
      const pair = list(stem, at, (point, pointAt) => pnidPoint(point, pointAt));
      if (pair.length !== 2) {
        return fail(at, "two points", pair.length);
      }
      return [pair[0], pair[1]] as [PnidPoint, PnidPoint];
    }),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
  };
}

function pnidValveBubble(value: unknown, path: string): PnidValveBubble {
  const raw = obj(value, path);
  return {
    valve: str(raw.valve, `${path}.valve`),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    letters: str(raw.letters, `${path}.letters`),
    number: str(raw.number, `${path}.number`),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
  };
}

function pnidSignal(value: unknown, path: string): PnidSignal {
  const raw = obj(value, path);
  return {
    kind: str(raw.kind, `${path}.kind`),
    bubble: str(raw.bubble, `${path}.bubble`),
    other: str(raw.other, `${path}.other`),
    points: list(raw.points, `${path}.points`, pnidPoint),
    link: nullable(raw.link, `${path}.link`, str),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
  };
}

function pnidTrip(value: unknown, path: string): PnidTrip {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    text: str(raw.text, `${path}.text`),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    bounds: pnidRect(raw.bounds, `${path}.bounds`),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
  };
}

function pnidNote(value: unknown, path: string): PnidNote {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    text: str(raw.text, `${path}.text`),
    number: nullable(raw.number, `${path}.number`, str),
    size: num(raw.size, `${path}.size`),
    about: list(raw.about, `${path}.about`, str),
    x: num(raw.x, `${path}.x`),
    y: num(raw.y, `${path}.y`),
    bounds: pnidRect(raw.bounds, `${path}.bounds`),
    primitives: list(raw.primitives, `${path}.primitives`, pnidPrimitive),
  };
}

function pnidDrawing(value: unknown, path: string): PnidDrawing {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    width: num(raw.width, `${path}.width`),
    height: num(raw.height, `${path}.height`),
    title_block: obj(raw.title_block, `${path}.title_block`),
    frame: list(raw.frame, `${path}.frame`, pnidPrimitive),
    items: list(raw.items, `${path}.items`, pnidItem),
    pipes: list(raw.pipes, `${path}.pipes`, pnidPipe),
    labels: list(raw.labels, `${path}.labels`, (entry, at) => {
      const label = obj(entry, at);
      return {
        at: pnidPoint(label.at, `${at}.at`),
        text: str(label.text, `${at}.text`),
        size: num(label.size, `${at}.size`),
        anchor: oneOf(label.anchor, `${at}.anchor`, PNID_ANCHORS),
        owner: str(label.owner, `${at}.owner`),
        kind: str(label.kind, `${at}.kind`),
      };
    }),
    marks: list(raw.marks, `${path}.marks`, pnidMark),
    bubbles: list(raw.bubbles, `${path}.bubbles`, pnidBubble),
    valve_bubbles: list(raw.valve_bubbles, `${path}.valve_bubbles`, pnidValveBubble),
    signals: list(raw.signals, `${path}.signals`, pnidSignal),
    trips: list(raw.trips, `${path}.trips`, pnidTrip),
    notes: list(raw.notes, `${path}.notes`, pnidNote),
  };
}

function pnidOutcome(value: unknown, path: string): PnidOutcome {
  const raw = obj(value, path);
  const outcome: PnidOutcome = {};
  if (raw.placed !== undefined && raw.placed !== null) {
    outcome.placed = str(raw.placed, `${path}.placed`);
  }
  if (raw.tag !== undefined) {
    outcome.tag = nullable(raw.tag, `${path}.tag`, str);
  }
  if (raw.mirrored !== undefined && raw.mirrored !== null) {
    outcome.mirrored = bool(raw.mirrored, `${path}.mirrored`);
  }
  if (raw.moved !== undefined) {
    outcome.moved = list(raw.moved, `${path}.moved`, str);
  }
  if (raw.duplicated !== undefined) {
    outcome.duplicated = list(raw.duplicated, `${path}.duplicated`, str);
  }
  if (raw.turned !== undefined) {
    outcome.turned = list(raw.turned, `${path}.turned`, str);
  }
  if (raw.ports !== undefined) {
    outcome.ports = list(raw.ports, `${path}.ports`, str);
  }
  return outcome;
}

function decodePnidEnvelope(value: unknown): PnidEnvelope {
  const path = "the p&id envelope";
  const raw = obj(value, path);
  const history = obj(raw.history, `${path}.history`);
  const counts = obj(raw.counts, `${path}.counts`);
  const outcome = nullable(raw.outcome, `${path}.outcome`, pnidOutcome);
  const envelope: PnidEnvelope = {
    ok: bool(raw.ok, `${path}.ok`),
    document: str(raw.document, `${path}.document`),
    drawing: pnidDrawing(raw.drawing, `${path}.drawing`),
    issues: list(raw.issues, `${path}.issues`, (entry, at) => {
      const issue = obj(entry, at);
      return {
        kind: str(issue.kind, `${at}.kind`),
        item: nullable(issue.item, `${at}.item`, str),
        port: nullable(issue.port, `${at}.port`, str),
        other: nullable(issue.other, `${at}.other`, str),
        detail: str(issue.detail, `${at}.detail`),
      };
    }),
    history: {
      undo: num(history.undo, `${path}.history.undo`),
      redo: num(history.redo, `${path}.history.redo`),
    },
    counts: {
      items: num(counts.items, `${path}.counts.items`),
      pipes: num(counts.pipes, `${path}.counts.pipes`),
      open_ports: num(counts.open_ports, `${path}.counts.open_ports`),
    },
  };
  if (outcome !== null) {
    envelope.outcome = outcome;
  }
  return envelope;
}

function decodePnidCatalogue(value: unknown): PnidCatalogue {
  const path = "the p&id catalogue";
  const raw = obj(value, path);
  return {
    sections: list(raw.sections, `${path}.sections`, (entry, at) => {
      const section = obj(entry, at);
      return {
        key: str(section.key, `${at}.key`),
        label: str(section.label, `${at}.label`),
      };
    }),
    groups: list(raw.groups, `${path}.groups`, (entry, at) => {
      const group = obj(entry, at);
      return {
        key: str(group.key, `${at}.key`),
        group: str(group.group, `${at}.group`),
        label: str(group.label, `${at}.label`),
      };
    }),
    symbols: list(raw.symbols, `${path}.symbols`, (entry, at) => {
      const symbol = obj(entry, at);
      return {
        key: str(symbol.key, `${at}.key`),
        dexpi_class: nullable(symbol.dexpi_class, `${at}.dexpi_class`, str),
        kind: str(symbol.kind, `${at}.kind`),
        label: str(symbol.label, `${at}.label`),
        label_en: str(symbol.label_en, `${at}.label_en`),
        role: str(symbol.role, `${at}.role`),
        width: num(symbol.width, `${at}.width`),
        height: num(symbol.height, `${at}.height`),
        tag_letter: nullable(symbol.tag_letter, `${at}.tag_letter`, str),
        placeable: bool(symbol.placeable, `${at}.placeable`),
      };
    }),
  };
}

export const parsePnidEnvelope = (json: string): PnidEnvelope =>
  parse(json, decodePnidEnvelope);
export const parsePnidDrawing = (json: string): PnidDrawing =>
  parse(json, (value) => pnidDrawing(value, "the p&id drawing"));
export const parsePnidCatalogue = (json: string): PnidCatalogue =>
  parse(json, decodePnidCatalogue);
export const parsePnidDxfExport = (json: string): PnidDxfExport =>
  parse(json, (value) => {
    const raw = obj(value, "the dxf export");
    return {
      dxf: str(raw.dxf, "dxf"),
      entities: num(raw.entities, "entities"),
      blocks: num(raw.blocks, "blocks"),
    };
  });

export const parsePnidDexpiExport = (json: string): PnidDexpiExport =>
  parse(json, (value) => {
    const path = "the p&id dexpi export";
    const raw = obj(value, path);
    return {
      xml: str(raw.xml, `${path}.xml`),
      written: num(raw.written, `${path}.written`),
      dropped: list(raw.dropped, `${path}.dropped`, str),
      stand_ins: list(raw.stand_ins, `${path}.stand_ins`, str),
    };
  });

const COVERAGE_STATUSES = [
  "modelled",
  "lossy",
  "ambiguous",
  "unmapped",
  "topology",
  "control",
  "drawing_only",
] as const;

const GROUP_KINDS = ["node", "edge", "annotation"] as const;
const PRIMITIVE_KINDS = ["polyline", "polygon", "ellipse", "ellipse_arc", "text"] as const;

function dexpiDiagnostic(value: unknown, path: string): DexpiDiagnostic {
  const raw = obj(value, path);
  return {
    severity: oneOf(raw.severity, `${path}.severity`, ["error", "warning", "info"] as const),
    code: str(raw.code, `${path}.code`),
    subject: str(raw.subject, `${path}.subject`),
    message: str(raw.message, `${path}.message`),
  };
}

function point(value: unknown, path: string): DrawingPoint {
  const raw = obj(value, path);
  return { x: num(raw.x, `${path}.x`), y: num(raw.y, `${path}.y`) };
}

function color(value: unknown, path: string): DrawingColor {
  const raw = obj(value, path);
  return {
    r: num(raw.r, `${path}.r`),
    g: num(raw.g, `${path}.g`),
    b: num(raw.b, `${path}.b`),
  };
}

function stroke(value: unknown, path: string): DrawingStroke {
  const raw = obj(value, path);
  return {
    color: color(raw.color, `${path}.color`),
    width: num(raw.width, `${path}.width`),
    dash: str(raw.dash, `${path}.dash`),
  };
}

function primitive(value: unknown, path: string): DrawingPrimitive {
  const raw = obj(value, path);
  const kind = oneOf(raw.kind, `${path}.kind`, PRIMITIVE_KINDS);
  const id = nullable(raw.id, `${path}.id`, str);
  switch (kind) {
    case "polyline":
      return {
        kind,
        id,
        points: list(raw.points, `${path}.points`, point),
        stroke: stroke(raw.stroke, `${path}.stroke`),
      };
    case "polygon":
      return {
        kind,
        id,
        points: list(raw.points, `${path}.points`, point),
        fill: str(raw.fill, `${path}.fill`),
        stroke: stroke(raw.stroke, `${path}.stroke`),
      };
    case "ellipse":
      return {
        kind,
        id,
        center: point(raw.center, `${path}.center`),
        radius_x: num(raw.radius_x, `${path}.radius_x`),
        radius_y: num(raw.radius_y, `${path}.radius_y`),
        rotation: num(raw.rotation, `${path}.rotation`),
        fill: str(raw.fill, `${path}.fill`),
        stroke: stroke(raw.stroke, `${path}.stroke`),
      };
    case "ellipse_arc":
      return {
        kind,
        id,
        center: point(raw.center, `${path}.center`),
        radius_x: num(raw.radius_x, `${path}.radius_x`),
        radius_y: num(raw.radius_y, `${path}.radius_y`),
        start_angle: num(raw.start_angle, `${path}.start_angle`),
        end_angle: num(raw.end_angle, `${path}.end_angle`),
        rotation: num(raw.rotation, `${path}.rotation`),
        stroke: stroke(raw.stroke, `${path}.stroke`),
      };
    case "text":
      return {
        kind,
        id,
        position: point(raw.position, `${path}.position`),
        text: str(raw.text, `${path}.text`),
        size: num(raw.size, `${path}.size`),
        rotation: num(raw.rotation, `${path}.rotation`),
        alignment: str(raw.alignment, `${path}.alignment`),
        color: color(raw.color, `${path}.color`),
      };
  }
}

function group(value: unknown, path: string): DrawingGroup {
  const raw = obj(value, path);
  return {
    kind: oneOf(raw.kind, `${path}.kind`, GROUP_KINDS),
    id: nullable(raw.id, `${path}.id`, str),
    represents: nullable(raw.represents, `${path}.represents`, str),
    primitives: list(raw.primitives, `${path}.primitives`, primitive),
  };
}

function drawing(value: unknown, path: string): Drawing {
  const raw = obj(value, path);
  const bounds = obj(raw.bounds, `${path}.bounds`);
  return {
    name: str(raw.name, `${path}.name`),
    units: nullable(raw.units, `${path}.units`, str),
    background: color(raw.background, `${path}.background`),
    bounds: {
      min_x: num(bounds.min_x, `${path}.bounds.min_x`),
      min_y: num(bounds.min_y, `${path}.bounds.min_y`),
      max_x: num(bounds.max_x, `${path}.bounds.max_x`),
      max_y: num(bounds.max_y, `${path}.bounds.max_y`),
    },
    origin: oneOf(raw.origin, `${path}.origin`, ["file", "derived"] as const),
    groups: list(raw.groups, `${path}.groups`, group),
  };
}

function coverage(value: unknown, path: string): ObjectCoverage {
  const raw = obj(value, path);
  return {
    id: str(raw.id, `${path}.id`),
    ty: str(raw.ty, `${path}.ty`),
    label: str(raw.label, `${path}.label`),
    unit: nullable(raw.unit, `${path}.unit`, str),
    azoth: nullable(raw.azoth, `${path}.azoth`, str),
    status: oneOf<CoverageStatus>(raw.status, `${path}.status`, COVERAGE_STATUSES),
    explanation: str(raw.explanation, `${path}.explanation`),
    alternatives: list(raw.alternatives, `${path}.alternatives`, str),
    imported: bool(raw.imported, `${path}.imported`),
    exportable: bool(raw.exportable, `${path}.exportable`),
    drawn: bool(raw.drawn, `${path}.drawn`),
    primitives: num(raw.primitives, `${path}.primitives`),
  };
}

function counts(value: unknown, path: string): CoverageCounts {
  const raw = obj(value, path);
  const field = (name: keyof CoverageCounts): number => num(raw[name], `${path}.${name}`);
  return {
    semantic: field("semantic"),
    modelled: field("modelled"),
    lossy: field("lossy"),
    ambiguous: field("ambiguous"),
    unmapped: field("unmapped"),
    topology: field("topology"),
    control: field("control"),
    drawing_only: field("drawing_only"),
    drawn: field("drawn"),
    not_drawn: field("not_drawn"),
    groups: field("groups"),
    primitives: field("primitives"),
    layout_positions: field("layout_positions"),
  };
}

function scaffold(value: unknown, path: string): Scaffold {
  const raw = obj(value, path);
  return {
    toml: str(raw.toml, `${path}.toml`),
    flowsheet_id: str(raw.flowsheet_id, `${path}.flowsheet_id`),
    instances: num(raw.instances, `${path}.instances`),
    connections: num(raw.connections, `${path}.connections`),
    recycles: num(raw.recycles, `${path}.recycles`),
    instruments: num(raw.instruments, `${path}.instruments`),
    signals: num(raw.signals, `${path}.signals`),
    layout_positions: num(raw.layout_positions, `${path}.layout_positions`),
    check_errors: num(raw.check_errors, `${path}.check_errors`),
    check_warnings: num(raw.check_warnings, `${path}.check_warnings`),
  };
}

function view(value: unknown, path: string): DexpiView {
  const raw = obj(value, path);
  return {
    format: oneOf(raw.format, `${path}.format`, ["dexpi20", "proteus"] as const),
    profile: nullable(raw.profile, `${path}.profile`, (entry, at) =>
      oneOf(entry, at, ["process", "plant"] as const),
    ),
    model_name: str(raw.model_name, `${path}.model_name`),
    model_uri: str(raw.model_uri, `${path}.model_uri`),
    drawing: nullable(raw.drawing, `${path}.drawing`, drawing),
    objects: list(raw.objects, `${path}.objects`, coverage),
    counts: counts(raw.counts, `${path}.counts`),
    diagnostics: list(raw.diagnostics, `${path}.diagnostics`, dexpiDiagnostic),
    scaffold: nullable(raw.scaffold, `${path}.scaffold`, scaffold),
  };
}

/** The module's or the server's answer to `inspect`: a view, or why there is none. */
export function decodeDexpiView(value: unknown): DexpiViewResponse {
  const raw = obj(value, "view response");
  const ok = bool(raw.ok, "view response.ok");
  const diagnostics = nullable(raw.diagnostics, "view response.diagnostics", (entry, path) =>
    list(entry, path, dexpiDiagnostic),
  );
  if (raw.view === undefined) {
    const response: DexpiViewResponse = { ok };
    if (diagnostics !== null) {
      response.diagnostics = diagnostics;
    }
    return response;
  }
  const decoded = view(raw.view, "view response.view");
  return diagnostics === null ? { ok, view: decoded } : { ok, view: decoded, diagnostics };
}

/** The exchange door's export answer. */
export function decodeDexpiExport(value: unknown): DexpiExport {
  const raw = obj(value, "export");
  const field = (name: keyof DexpiExport): number => num(raw[name], `export.${name}`);
  return {
    ok: bool(raw.ok, "export.ok"),
    xml: nullable(raw.xml, "export.xml", str),
    diagnostics: list(raw.diagnostics, "export.diagnostics", dexpiDiagnostic),
    steps: field("steps"),
    streams: field("streams"),
    items: field("items"),
    segments: field("segments"),
    diagram_groups: field("diagram_groups"),
    diagram_primitives: field("diagram_primitives"),
  };
}

//! The command line itself: what `azoth` accepts.
//!
//! Here rather than in `main.rs` because a binary's items are not reachable from an
//! integration test, and what a user types is the part of a CLI that breaks first.
//!
//! `pipe` and `fittings` take no `--keycard`: neither resolves a substance the way the card
//! addresses them, so a card passed to one would change no answer. The sections that could feed
//! them, `fluids` and `fittings`, are `compiled`-stage and nothing reads them at run time.
//! [`CrosscheckArgs`] does take one, because it is the only subcommand that resolves a
//! substance by name and would therefore read a card's `components`, `kij` or `models`.

use clap::{Parser, Subcommand};

/// Open, validated chemical engineering calculations.
#[derive(Debug, Parser)]
#[command(name = "azoth", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Pressure drop through a pipe with fittings.
    Pipe(PipeArgs),

    /// List the fitting ids the registry knows about.
    Fittings,

    /// Validate a flowsheet against the unit-operation palette.
    Check(CheckArgs),

    /// Run a flowsheet to its steady state.
    Run(RunArgs),

    /// Build the CO2 capture template flowsheet plan.
    Template(TemplateArgs),

    /// Print the unit-operation palette as a form per entry.
    Forms(FormsArgs),

    /// Apply one command to a flowsheet and print what it made.
    Edit(EditArgs),

    /// Serve the flowsheet as MCP tools over stdio, for an agent.
    Mcp(McpArgs),

    /// Serve one flowsheet over HTTP, for clients that cannot run the kernels themselves: the
    /// editor's calls at `POST /rpc`, and the MCP tools at `POST /mcp` over the same document.
    Serve(ServeArgs),

    /// Apply one command to a calculation book, calculate, and print the sheet envelope.
    Sheets(SheetsArgs),

    /// Apply one command to a safety study, calculate, and print the study envelope.
    Safety(SafetyArgs),

    /// Cross-check a NeqSim flash request: one `runFlash` document per line in, one verdict per
    /// line out.
    Crosscheck(CrosscheckArgs),

    /// Exchange a flowsheet as a DEXPI 2.0 Process model, and back.
    Dexpi(DexpiArgs),

    /// Edit a native P&ID, and exchange it as DEXPI or DXF.
    Pnid(PnidArgs),
}

#[derive(Debug, clap::Args)]
pub struct PnidArgs {
    #[command(subcommand)]
    pub command: PnidCommand,
}

#[derive(Debug, Subcommand)]
pub enum PnidCommand {
    /// Print the symbol palette.
    Catalogue(PnidCatalogueArgs),
    /// Print the authoring checks.
    Check(PnidInputArgs),
    /// Print the projected drawing.
    Drawing(PnidInputArgs),
    /// Apply one command and print the envelope.
    Edit(PnidEditArgs),
    /// Write the sheet as DEXPI XML, DXF or SVG.
    Export(PnidExportArgs),
    /// Read a Proteus file into the native TOML.
    Import(PnidImportArgs),
    /// Place a first-cut P&ID from a flowsheet.
    FromFlowsheet(PnidFromFlowsheetArgs),
    /// Write the projected sheet as SVG.
    Render(PnidRenderArgs),
    /// Compare a drawing with its flowsheet.
    Reconcile(PnidReconcileArgs),
    /// Check, render or exchange a multi-sheet drawing set.
    Set(PnidSetArgs),
}

#[derive(Debug, clap::Args)]
pub struct PnidSetArgs {
    #[command(subcommand)]
    pub command: PnidSetCommand,
}

#[derive(Debug, Subcommand)]
pub enum PnidSetCommand {
    /// Check connector pairs, tags, lines and sheet numbering across the set.
    Check {
        /// The set manifest `set.toml`.
        #[arg(long)]
        input: std::path::PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Write the combined Plant/Diagram DEXPI package.
    Export {
        /// The set manifest `set.toml`.
        #[arg(long)]
        input: std::path::PathBuf,
        /// `dexpi`.
        #[arg(long, default_value = "dexpi")]
        format: String,
        /// The file to write; `-` is stdout.
        #[arg(long)]
        out: String,
        #[arg(long)]
        json: bool,
    },
    /// Write one SVG per sheet into a directory.
    Render {
        /// The set manifest `set.toml`.
        #[arg(long)]
        input: std::path::PathBuf,
        /// The output directory.
        #[arg(long)]
        out: std::path::PathBuf,
    },
}

#[derive(Debug, clap::Args)]
pub struct PnidCatalogueArgs {
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct PnidInputArgs {
    /// The native `.pnid.toml`. A blank A3 sheet when absent.
    #[arg(long)]
    pub input: Option<std::path::PathBuf>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct PnidEditArgs {
    #[arg(long)]
    pub input: Option<std::path::PathBuf>,
    /// The command, as its JSON.
    #[arg(long)]
    pub command: String,
    /// Write the edited document here; `-` is stdout.
    #[arg(long)]
    pub out: Option<String>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct PnidExportArgs {
    #[arg(long)]
    pub input: Option<std::path::PathBuf>,
    /// `dexpi` or `dxf`.
    #[arg(long, default_value = "dexpi")]
    pub format: String,
    /// The file to write; `-` is stdout.
    #[arg(long)]
    pub out: String,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct PnidImportArgs {
    /// The Proteus/DEXPI 1.x XML.
    #[arg(long)]
    pub input: std::path::PathBuf,
    /// The native TOML to write; `-` is stdout.
    #[arg(long)]
    pub out: String,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct PnidFromFlowsheetArgs {
    /// The flowsheet TOML.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,
    /// The sheet size: A0, A1, A2, A3 or A4.
    #[arg(long, default_value = "a1")]
    pub sheet: String,
    /// The drawing number.
    #[arg(long)]
    pub drawing_no: Option<String>,
    /// The issue revision.
    #[arg(long)]
    pub revision: Option<String>,
    /// The drawing title.
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub project: Option<String>,
    #[arg(long)]
    pub plant: Option<String>,
    /// The native TOML to write; `-` is stdout.
    #[arg(long, default_value = "-")]
    pub out: String,
    /// Write the report JSON here instead of printing it.
    #[arg(long)]
    pub report: Option<std::path::PathBuf>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct PnidRenderArgs {
    #[arg(long)]
    pub input: std::path::PathBuf,
    /// The SVG to write; `-` is stdout.
    #[arg(long, default_value = "-")]
    pub out: String,
}

#[derive(Debug, clap::Args)]
pub struct PnidReconcileArgs {
    #[arg(long)]
    pub input: std::path::PathBuf,
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct DexpiArgs {
    #[command(subcommand)]
    pub command: DexpiCommand,
}

#[derive(Debug, Subcommand)]
pub enum DexpiCommand {
    /// Write a flowsheet, and its run, as a DEXPI 2.0 Process exchange.
    Export(DexpiExportArgs),

    /// Read a DEXPI 2.0 Process exchange as a flowsheet scaffold.
    Import(DexpiImportArgs),

    /// Check a DEXPI 2.0 document against the semantic rules, and optionally the schema.
    Validate(DexpiValidateArgs),

    /// Read a drawing and report what it would become: coverage, layout and the scaffold.
    View(DexpiViewArgs),
}

#[derive(Debug, clap::Args)]
pub struct DexpiExportArgs {
    /// The flowsheet to exchange. It declares its own inputs and is run before a Process export.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,

    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// The information model to write: `process` for a PFD/BFD, `plant` for a P&ID.
    #[arg(long, default_value = "process")]
    pub profile: String,

    /// The DEXPI XML file to write.
    #[arg(long)]
    pub out: std::path::PathBuf,

    /// Include mappings whose DEXPI type loses something, named in the report.
    #[arg(long)]
    pub allow_lossy_mappings: bool,

    /// Map a refused palette unit to a DEXPI type, as `unit_ops.ejector=Process/Process.Pumping`.
    /// Repeatable. The override is recorded in the report.
    #[arg(long = "map")]
    pub maps: Vec<String>,

    /// Write each `[[recycles]]` entry as a `TransportingFluids` step.
    #[arg(long)]
    pub project_recycles: bool,

    /// Write the `Azoth/…` properties that make an azoth round trip exact.
    #[arg(long)]
    pub with_azoth_extensions: bool,

    /// Write topology only, without running the flowsheet.
    #[arg(long)]
    pub topology_only: bool,

    /// Draw the exchange as generic `Core/Diagram` primitives: a PFD or simplified P&ID.
    #[arg(long)]
    pub with_drawing: bool,

    /// Publish an unconverged run's numbers rather than refusing.
    #[arg(long)]
    pub allow_unconverged: bool,

    /// Print the report as JSON rather than as a report.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct DexpiImportArgs {
    /// The DEXPI XML file to read.
    #[arg(long = "input")]
    pub input: std::path::PathBuf,

    /// The flowsheet TOML to write.
    #[arg(long)]
    pub out: std::path::PathBuf,

    /// The palette directory the ports are named from.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// The profile to read as: `auto` takes it from the document's imports, `process` or
    /// `plant` refuses a mismatch.
    #[arg(long, default_value = "auto")]
    pub profile: String,

    /// Refuse every warning, not only an error.
    #[arg(long)]
    pub strict: bool,

    /// Drop the positions a drawing carries; the editor then uses its deterministic layering.
    #[arg(long)]
    pub no_layout: bool,

    /// Print the report as JSON rather than as a report.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct DexpiViewArgs {
    /// The DEXPI XML file to read.
    #[arg(long = "input")]
    pub input: std::path::PathBuf,

    /// The palette directory the coverage is described against.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// Print the view as JSON rather than as a summary.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct DexpiValidateArgs {
    /// The DEXPI XML file to check.
    #[arg(long = "input")]
    pub input: std::path::PathBuf,

    /// Also validate against the official DEXPI XSD, through `xmllint`. Fails when `xmllint` is
    /// absent rather than reporting a check it did not run.
    #[arg(long)]
    pub xsd: bool,

    /// Print the report as JSON rather than as a report.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct CrosscheckArgs {
    /// A keycard of overrides, for substances or parameters azoth's databank does not carry.
    ///
    /// Optional, and usually unnecessary: the databank is generated from NeqSim's own `COMP.csv`
    /// and `INTER.csv`, so a fluid of ordinary components resolves by name alone. The card is for
    /// the case where the caller's data differs from NeqSim's shipped table, which is exactly the
    /// case where their own input carries the difference.
    #[arg(long)]
    pub keycard: Option<std::path::PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct ServeArgs {
    /// The flowsheet to serve. It is read once and edited in place for the life of the process;
    /// the file itself is never written.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,

    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// The calculation book to serve at `/sheets`. A blank book when absent.
    #[arg(long)]
    pub calc_book: Option<std::path::PathBuf>,

    /// The safety study to serve at `/safety`. A blank study when absent.
    #[arg(long)]
    pub safety_study: Option<std::path::PathBuf>,

    /// The P&ID to serve at `/pnid`. A blank A3 sheet when absent.
    #[arg(long)]
    pub pnid: Option<std::path::PathBuf>,

    /// The port to listen on, on 127.0.0.1. `0` asks the operating system for a free one, which is
    /// printed either way.
    #[arg(long, default_value_t = 7373)]
    pub port: u16,

    /// An origin a browser page may call this from, e.g. `http://localhost:5173`. Repeatable.
    ///
    /// **None by default, and that is the safe default**: a response without this header is one a
    /// page cannot read, so a server started without it is reachable by `curl` and by nothing in a
    /// tab. Without it, any page a user happened to have open could edit the document.
    #[arg(long = "allow-origin")]
    pub allow_origins: Vec<String>,
}

#[derive(Debug, clap::Args)]
pub struct McpArgs {
    /// The flowsheet to serve. It is read once and edited in place for the life of the process;
    /// the file itself is never written.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,

    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// Do not run the document after each call.
    ///
    /// The default runs it, because the envelope is what every call answers with and the values
    /// are the half of it a caller cannot otherwise ask for — there is no `run` tool, since a tool
    /// that ran the session would be a command the command model does not have. The cost is that
    /// every call pays the physics; this is the flag for a document where that is too much.
    #[arg(long)]
    pub no_run: bool,
}

#[derive(Debug, clap::Args)]
pub struct FormsArgs {
    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// Include the agent's tool schema, projected from the command model.
    #[arg(long)]
    pub tools: bool,
}

#[derive(Debug, clap::Args)]
pub struct EditArgs {
    /// The flowsheet to edit.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,

    /// The command, as the JSON object the middleware's command model reads.
    #[arg(long)]
    pub command: String,

    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// Run the edited document as well, and report what it reached.
    #[arg(long)]
    pub run: bool,

    /// Print the whole envelope as JSON rather than as a report.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct SheetsArgs {
    /// The calculation book to open.
    #[arg(long)]
    pub book: std::path::PathBuf,

    /// One command, as the JSON object the sheet command model reads.
    #[arg(long)]
    pub command: Option<String>,

    /// Calculate one sheet, or `all` for every ready stale sheet.
    #[arg(long)]
    pub calculate: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct SafetyArgs {
    /// The safety study to open.
    #[arg(long)]
    pub study: std::path::PathBuf,

    /// One command, as the JSON object the safety command model reads.
    #[arg(long)]
    pub command: Option<String>,

    /// `all`, `scenario:<id>` or `bowtie:<id>`.
    #[arg(long)]
    pub calculate: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct RunArgs {
    /// The flowsheet to run. It declares its own inputs.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,

    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,

    /// Print the result as JSON rather than as a report.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct TemplateArgs {
    /// Flue-gas component names, comma-separated.
    #[arg(long, value_delimiter = ',', required = true)]
    pub feed_components: Vec<String>,

    /// Flue-gas mole fractions, comma-separated.
    #[arg(
        long,
        value_delimiter = ',',
        required = true,
        allow_hyphen_values = true
    )]
    pub feed_z: Vec<f64>,

    /// Feed pressure in Pa; absent or non-positive takes the class default 1.5 bara.
    #[arg(long, allow_hyphen_values = true)]
    pub feed_pressure: Option<f64>,

    /// Feed temperature in K; absent or non-positive takes the class default 313.15 K.
    #[arg(long, allow_hyphen_values = true)]
    pub feed_temperature: Option<f64>,

    /// Feed mass flow in kg/s; absent or non-positive takes the class default 100000 kg/hr.
    #[arg(long, allow_hyphen_values = true)]
    pub feed_flow_rate: Option<f64>,

    /// Amine display name: MEA, DEA, MDEA, MDEA+PZ or the class's MDEA fallback.
    #[arg(long)]
    pub amine_type: Option<String>,

    /// Amine mass fraction.
    #[arg(long, allow_hyphen_values = true)]
    pub amine_concentration: Option<f64>,

    /// Reboiler temperature in K; absent takes the amine row's Celsius default plus 273.15.
    #[arg(long, allow_hyphen_values = true)]
    pub reboiler_temperature: Option<f64>,

    /// Lean amine temperature in K; absent takes the class default 313.15 K.
    #[arg(long, allow_hyphen_values = true)]
    pub lean_amine_temperature: Option<f64>,

    /// CO2 removal target; absent takes 0.90.
    #[arg(long, allow_hyphen_values = true)]
    pub co2_removal_target: Option<f64>,

    /// Absorber stages; absent takes 20.
    #[arg(long, allow_hyphen_values = true)]
    pub absorber_stages: Option<u32>,

    /// Print the plan and preflight as JSON rather than the canonical flowsheet TOML.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, clap::Args)]
pub struct CheckArgs {
    /// The flowsheet to validate.
    #[arg(long)]
    pub flowsheet: std::path::PathBuf,

    /// The palette directory. Defaults to the shipped `specs/unit_ops`.
    #[arg(long, default_value = "specs/unit_ops")]
    pub palette: std::path::PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct PipeArgs {
    /// Fluid to use. Built in: water, air.
    #[arg(long, default_value = "water")]
    pub fluid: String,

    /// Fluid temperature, in degrees Celsius.
    #[arg(long, default_value_t = 20.0)]
    pub temperature: f64,

    /// Volumetric or mass flow rate, in the unit given by --flow-unit.
    #[arg(long)]
    pub flow: f64,

    /// Unit of --flow.
    #[arg(long, default_value = "m3/h")]
    pub flow_unit: String,

    /// Pipe internal diameter, in metres.
    #[arg(long)]
    pub diameter: f64,

    /// Pipe length, in metres.
    #[arg(long)]
    pub length: f64,

    /// Absolute pipe roughness, in metres. Defaults to 0.046 mm (commercial
    /// steel); the report says so when this default is used.
    #[arg(long)]
    pub roughness: Option<f64>,

    /// Comma-separated fitting ids, e.g. "90_elbow,gate_valve_open". Run
    /// `azoth fittings` to see the registry.
    #[arg(long, default_value = "")]
    pub fittings: String,

    /// Which friction factor correlation to use.
    #[arg(long, default_value = "colebrook")]
    pub friction_method: String,
}

impl PipeArgs {
    /// The fitting ids as a list, from the comma-separated argument.
    ///
    /// Whitespace around an id is the caller's, not part of the id: `"a, b"` and
    /// `"a,b"` name the same two fittings. Empty entries are dropped so a trailing
    /// comma is not an unknown fitting.
    #[must_use]
    pub fn fitting_ids(&self) -> Vec<String> {
        self.fittings
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }
}

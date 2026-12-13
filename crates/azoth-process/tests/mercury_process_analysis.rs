//! `process.mercury_process_analysis` against its recorded-row contract.
//!
//! The full gas process is pinned by the spec cases against
//! `validation/neqsim/captures/mercury_process_analysis_probe.tsv`; these tests pin the
//! discovery, the labels, the statuses, the separator closure and the refusals on small
//! synthetic processes.

use azoth_core::units::{kelvins, kilograms_per_second, pascals};
use azoth_process::models::mercury_process_analysis::{
    MercuryProcessAnalysisResult, MercuryProcessEdge, MercuryProcessUnit, mercury_process_analysis,
};

const COMPONENTS: [&str; 2] = ["methane", "mercury"];
const Z: [f64; 2] = [1.0 - 5.0e-9, 5.0e-9];
const N: f64 = 10.0;

fn negligible(value: f64, scale: f64, what: &str) {
    assert!(
        value.abs() <= 1.0e-12 * scale.abs().max(f64::MIN_POSITIVE),
        "{what}: {value} is not negligible against {scale}"
    );
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let error = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        error <= tolerance,
        "{what}: {actual} against {expected}, relative error {error:.3e} > {tolerance:.3e}"
    );
}

fn unit(
    name: &str,
    class: &str,
    is_stream: bool,
    stream_index: Option<f64>,
    is_separator: bool,
    state: &str,
    free: f64,
) -> MercuryProcessUnit {
    MercuryProcessUnit {
        name: name.to_string(),
        unit_class: class.to_string(),
        is_stream,
        stream_index,
        is_separator,
        free_mercury_state: state.to_string(),
        free_mercury_accumulation: free,
    }
}

fn edge(
    unit_name: &str,
    unit_order: f64,
    stream_index: f64,
    side: &str,
    order: f64,
) -> MercuryProcessEdge {
    MercuryProcessEdge {
        unit_name: unit_name.to_string(),
        unit_order,
        stream_index,
        side: side.to_string(),
        stream_order: order,
    }
}

#[allow(clippy::too_many_arguments)] // one per recorded array
fn run(
    components: &[&str],
    labels: &[&str],
    n: &[f64],
    z: &[Vec<f64>],
    p: &[f64],
    t: &[f64],
    mass: &[f64],
    units: &[MercuryProcessUnit],
    edges: &[MercuryProcessEdge],
) -> azoth_core::Result<MercuryProcessAnalysisResult> {
    mercury_process_analysis(
        &components
            .iter()
            .map(|name| (*name).to_string())
            .collect::<Vec<_>>(),
        "srk",
        &labels
            .iter()
            .map(|name| (*name).to_string())
            .collect::<Vec<_>>(),
        n,
        z,
        &p.iter().map(|value| pascals(*value)).collect::<Vec<_>>(),
        &t.iter().map(|value| kelvins(*value)).collect::<Vec<_>>(),
        &mass
            .iter()
            .map(|value| kilograms_per_second(*value))
            .collect::<Vec<_>>(),
        units,
        edges,
    )
}

fn feed_and_separator(
    free: f64,
    state: &str,
    gas_n: f64,
    liquid_n: f64,
) -> MercuryProcessAnalysisResult {
    let units = [
        unit("feed", "Stream", true, Some(0.0), false, "none", 0.0),
        unit("separator", "Separator", false, None, true, state, free),
    ];
    let edges = [
        edge("separator", 1.0, 0.0, "inlet", 0.0),
        edge("separator", 1.0, 1.0, "outlet", 0.0),
        edge("separator", 1.0, 2.0, "outlet", 1.0),
    ];
    run(
        &COMPONENTS,
        &["feed", "gasOut", "liquidOut"],
        &[N, gas_n, liquid_n],
        &[Z.to_vec(), Z.to_vec(), Z.to_vec()],
        &[50.0e5, 50.0e5, 50.0e5],
        &[300.0, 300.0, 300.0],
        &[1.0, 0.6, 0.4],
        &units,
        &edges,
    )
    .expect("the recorded process resolves")
}

#[test]
fn a_two_stream_process_labels_and_balances() {
    let result = feed_and_separator(0.0, "none", 6.0, 4.0);
    assert_eq!(result.streams.len(), 3);
    assert_eq!(result.streams[0].label, "feed");
    assert_eq!(result.streams[1].label, "gasOut");
    assert_eq!(result.streams[2].label, "liquidOut");
    assert!(result.streams[0].feed);
    assert!(
        !result.streams[0].product,
        "the separator consumes the feed"
    );
    assert!(!result.streams[1].feed);
    assert!(result.streams[1].product);
    assert_eq!(result.streams[1].source_unit, "separator");
    assert_eq!(result.streams[1].status, "ok");
    assert_eq!(result.units.len(), 1);
    assert_eq!(result.units[0].name, "separator");
    assert_eq!(result.units[0].unit_class, "Separator");
    negligible(
        result.units[0].mercury_retained,
        result.feed_mercury_flow,
        "unit retained",
    );
    close(result.feed_mercury_flow, N * Z[1], 1e-12, "feed");
    close(result.product_mercury_flow, N * Z[1], 1e-12, "product");
    negligible(
        result.balance_error,
        result.feed_mercury_flow,
        "balance error",
    );
    assert!(!result.has_free_mercury);
}

#[test]
fn duplicate_stream_names_take_the_producer() {
    let units = [
        unit("first feed", "Stream", true, Some(0.0), false, "none", 0.0),
        unit("first", "Separator", false, None, false, "none", 0.0),
        unit("second feed", "Stream", true, Some(1.0), false, "none", 0.0),
        unit("second", "Separator", false, None, false, "none", 0.0),
    ];
    let edges = [
        edge("first", 1.0, 0.0, "inlet", 0.0),
        edge("first", 1.0, 2.0, "outlet", 0.0),
        edge("second", 3.0, 1.0, "inlet", 0.0),
        edge("second", 3.0, 3.0, "outlet", 0.0),
    ];
    let result = run(
        &COMPONENTS,
        &["first feed", "second feed", "out", "out"],
        &[N, N, N, N],
        &[Z.to_vec(), Z.to_vec(), Z.to_vec(), Z.to_vec()],
        &[50.0e5, 50.0e5, 50.0e5, 50.0e5],
        &[300.0, 300.0, 300.0, 300.0],
        &[1.0, 1.0, 1.0, 1.0],
        &units,
        &edges,
    )
    .expect("the recorded process resolves");
    assert_eq!(result.streams[1].label, "first.out");
    assert_eq!(result.streams[3].label, "second.out");
    assert_eq!(result.streams[1].source_unit, "first");
    assert_eq!(result.streams[3].source_unit, "second");
    assert!(result.streams[1].product, "no unit consumes the outlet");

    let units = [
        unit("feed", "Stream", true, Some(0.0), false, "none", 0.0),
        unit("twin", "Separator", false, None, false, "none", 0.0),
    ];
    let edges = [
        edge("twin", 1.0, 0.0, "inlet", 0.0),
        edge("twin", 1.0, 1.0, "outlet", 0.0),
        edge("twin", 1.0, 2.0, "outlet", 1.0),
    ];
    let result = run(
        &COMPONENTS,
        &["feed", "dup", "dup"],
        &[N, 6.0, 4.0],
        &[Z.to_vec(), Z.to_vec(), Z.to_vec()],
        &[50.0e5, 50.0e5, 50.0e5],
        &[300.0, 300.0, 300.0],
        &[1.0, 0.6, 0.4],
        &units,
        &edges,
    )
    .expect("the recorded process resolves");
    assert_eq!(result.streams[1].label, "twin.dup");
    assert_eq!(result.streams[2].label, "twin.dup (2)");
}

#[test]
fn no_flow_and_no_mercury_statuses() {
    let units = [unit("feed", "Stream", true, Some(0.0), false, "none", 0.0)];
    let result = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[Z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[0.0],
        &units,
        &[],
    )
    .expect("a zero-flow stream is a value");
    assert_eq!(result.streams[0].status, "no flow");
    assert_eq!(result.streams[0].phase_count, 0);

    let components = ["methane", "n-heptane"];
    let z = [0.9, 0.1];
    let result = run(
        &components,
        &["feed"],
        &[N],
        &[z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &units,
        &[],
    )
    .expect("a mercury-free stream is a value");
    assert_eq!(result.streams[0].status, "no mercury");
    assert_eq!(result.streams[0].phase_count, 0);
    close(result.feed_mercury_flow, 0.0, 0.0, "feed");
    close(
        result.mercury_molar_mass.value,
        0.20059,
        1e-12,
        "default molar mass",
    );
}

#[test]
fn a_failed_equilibrium_is_a_status() {
    let units = [unit("feed", "Stream", true, Some(0.0), false, "none", 0.0)];
    let result = run(
        &["mercury"],
        &["feed"],
        &[N],
        &[vec![1.0]],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &units,
        &[],
    )
    .expect("a failed stream is a status, not a call error");
    assert!(
        result.streams[0].status.starts_with("failed:"),
        "{}",
        result.streams[0].status
    );
    close(
        result.streams[0].mercury_flow,
        N,
        1e-12,
        "the failed stream's total",
    );
    close(
        result.feed_mercury_flow,
        N,
        1e-12,
        "the balance still counts it",
    );
}

#[test]
fn a_separator_accumulation_closes_the_balance() {
    let result = feed_and_separator(2.0e-8, "solid", 6.0, 0.0);
    assert!(result.has_free_mercury);
    close(
        result.units[0].free_mercury_accumulation,
        2.0e-8,
        1e-12,
        "free",
    );
    close(result.units[0].mercury_retained, 2.0e-8, 1e-12, "retained");
    close(
        result.retained_mercury_flow,
        2.0e-8,
        1e-12,
        "report retained",
    );
    close(
        result.free_mercury_accumulation,
        2.0e-8,
        1e-12,
        "report free",
    );
    close(
        result.balance_error,
        0.0,
        1e-6 * result.feed_mercury_flow,
        "the balance closes",
    );
    assert_eq!(result.units[0].free_mercury_state, "solid");
}

#[test]
fn the_refusals() {
    let good_units = [unit("feed", "Stream", true, Some(0.0), false, "none", 0.0)];
    let no_index = [unit("feed", "Stream", true, None, false, "none", 0.0)];
    let error = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[Z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &no_index,
        &[],
    )
    .expect_err("a stream unit without its stream is refused");
    assert!(error.to_string().contains("stream_index"));

    let index_on_unit = [unit(
        "separator",
        "Separator",
        false,
        Some(0.0),
        false,
        "none",
        0.0,
    )];
    let error = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[Z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &index_on_unit,
        &[],
    )
    .expect_err("a non-stream unit with a stream index is refused");
    assert!(error.to_string().contains("stream_index"));

    let accumulation = [unit(
        "separator",
        "Separator",
        false,
        None,
        false,
        "solid",
        1.0,
    )];
    let error = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[Z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &accumulation,
        &[],
    )
    .expect_err("a non-separator can not carry free mercury");
    assert!(error.to_string().contains("free_mercury_accumulation"));

    let error = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[vec![0.5, 0.4]],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &good_units,
        &[],
    )
    .expect_err("a composition that does not sum to one is refused");
    assert!(error.to_string().contains("sums to"));

    let mismatched = [edge("other", 0.0, 0.0, "inlet", 0.0)];
    let error = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[Z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &good_units,
        &mismatched,
    )
    .expect_err("an edge naming another unit is refused");
    assert!(error.to_string().contains("unit_name"));

    let gap = [edge("feed", 0.0, 0.0, "inlet", 1.0)];
    let error = run(
        &COMPONENTS,
        &["feed"],
        &[N],
        &[Z.to_vec()],
        &[50.0e5],
        &[300.0],
        &[1.0],
        &good_units,
        &gap,
    )
    .expect_err("a stream order with a gap is refused");
    assert!(error.to_string().contains("stream_order"));
}

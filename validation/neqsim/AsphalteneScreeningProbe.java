// AsphalteneScreeningProbe - the two pure asphaltene screens at the pin, printed so each can be
// ported.
//
// DeBoerAsphalteneScreening's three plotted boundaries and their cap, the undersaturation, API,
// risk index and classification over the upstream test states; and
// RefractiveIndexAsphalteneScreening's density correlation, SARA onset correlation, stability
// bands and critical dilution ratio, including every branch where the class answers NaN.
//
// The values are the class's own; the upstream tests are DeBoerAsphalteneScreeningTest,
// AsphalteneValidationTest, AsphalteneScreeningAndSolubilityFixesTest and the refractive-index
// cases in AsphalteneMultiMethodBenchmarkTest.
//
//   ../../tools/gated.sh javac -proc:none -cp neqsim-0e34f48.jar AsphalteneScreeningProbe.java
//   ../../tools/gated.sh java -cp .:neqsim-0e34f48.jar AsphalteneScreeningProbe > captures/asphaltene_screening_probe.tsv

import java.util.Locale;
import neqsim.pvtsimulation.flowassurance.DeBoerAsphalteneScreening;
import neqsim.pvtsimulation.flowassurance.RefractiveIndexAsphalteneScreening;

public class AsphalteneScreeningProbe {

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%s = %.17g%n", key, value);
  }

  private static void row(String key, String value) {
    System.out.println(key + " = " + value);
  }

  // The raw quadratics, which the class keeps private; printed to show what the cap changes.
  private static double raw(double density, double a, double b, double c) {
    return a * density * density + b * density + c;
  }

  private static void boundaries() {
    System.out.println("# --- DeBoerAsphalteneScreening.boundaries ---");
    double[] densities = {600.0, 650.0, 700.0, 750.0, 800.0, 850.0, 900.0, 950.0, 1000.0};
    for (double density : densities) {
      String at = String.format(Locale.ROOT, "boundaries[rho=%.17g]", density);
      row(at + ".raw_no_problem", raw(density, 1.2e-3, -1.2, 350.0));
      row(at + ".raw_slight", raw(density, 2.0e-3, -2.3, 720.0));
      row(at + ".raw_severe", raw(density, 3.5e-3, -4.0, 1250.0));
      double[] bounds = DeBoerAsphalteneScreening.boundaries(density);
      row(at + ".no_problem", bounds[0]);
      row(at + ".slight", bounds[1]);
      row(at + ".severe", bounds[2]);
    }
  }

  private static void screening() {
    System.out.println("# --- DeBoerAsphalteneScreening ---");
    // reservoir bara, saturation bara, density kg/m3, asphaltene content.
    double[][] states = {
        {400.0, 150.0, 800.0, 0.0},
        {200.0, 180.0, 850.0, 0.0},
        {600.0, 100.0, 700.0, 0.0},
        {350.0, 150.0, 800.0, 0.0},
        {350.0, 150.0, 750.0, 0.0},
        {350.0, 150.0, 750.0, 0.001},
        {350.0, 150.0, 750.0, 0.01},
        {350.0, 150.0, 750.0, 0.02},
        {350.0, 150.0, 750.0, 0.05},
        {350.0, 150.0, 750.0, 0.10},
        {100.0, 150.0, 850.0, 0.0},
        {450.0, 150.0, 750.0, 0.0},
        {400.0, 150.0, 0.0, 0.0},
        {400.0, 150.0, -100.0, 0.0}};
    for (double[] state : states) {
      DeBoerAsphalteneScreening screen =
          new DeBoerAsphalteneScreening(state[0], state[1], state[2]);
      screen.setAsphalteneContent(state[3]);
      String at =
          String.format(
              Locale.ROOT,
              "screening[res=%.17g,sat=%.17g,rho=%.17g,content=%.17g]",
              state[0],
              state[1],
              state[2],
              state[3]);
      row(at + ".undersaturation_bar", screen.getUndersaturationPressure());
      row(at + ".api", screen.getAPIGravity());
      row(at + ".critical_bar", DeBoerAsphalteneScreening.boundaries(state[2])[0]);
      row(at + ".risk_index", screen.calculateRiskIndex());
      DeBoerAsphalteneScreening.DeBoerRisk risk = screen.evaluateRisk();
      row(at + ".risk", risk.name());
      row(at + ".risk_description", risk.getDescription());
    }
  }

  private static void refractive_index_from_density() {
    System.out.println("# --- RefractiveIndexAsphalteneScreening.estimateRIFromDensity ---");
    double[] densities = {0.0, 650.0, 750.0, 800.0, 850.0, 900.0, 950.0, 1000.0, 2150.0, 2400.0};
    for (double density : densities) {
      RefractiveIndexAsphalteneScreening screen = new RefractiveIndexAsphalteneScreening();
      row(
          String.format(Locale.ROOT, "ri_from_density[rho=%.17g]", density),
          screen.estimateRIFromDensity(density));
    }
  }

  private static void onset_from_sara() {
    System.out.println("# --- RefractiveIndexAsphalteneScreening.estimateOnsetRIFromSARA ---");
    // saturates, aromatics, resins, asphaltenes (mass fractions, as given).
    double[][] rows = {
        {0.45, 0.25, 0.20, 0.10},
        {0.0, 0.0, 0.0, 0.0},
        {0.45, 0.25, 0.01, 0.10},
        {0.45, 0.25, 0.90, 0.10},
        {0.0, 1.0, 0.0, 0.01},
        {0.90, 0.10, 0.0, 0.90}};
    for (double[] sara : rows) {
      RefractiveIndexAsphalteneScreening screen = new RefractiveIndexAsphalteneScreening();
      row(
          String.format(
              Locale.ROOT,
              "onset_ri[sat=%.17g,aro=%.17g,res=%.17g,asph=%.17g]",
              sara[0],
              sara[1],
              sara[2],
              sara[3]),
          screen.estimateOnsetRIFromSARA(sara[0], sara[1], sara[2], sara[3]));
    }
  }

  private static void report_stability(String at, RefractiveIndexAsphalteneScreening screen) {
    row(at + ".margin", screen.getRIStabilityMargin());
    RefractiveIndexAsphalteneScreening.RIStability stability = screen.evaluateStability();
    row(at + ".stability", stability.name());
    row(at + ".stability_description", stability.getDescription());
  }

  private static void stability() {
    System.out.println("# --- RefractiveIndexAsphalteneScreening stability ---");
    double[][] pairs = {
        {1.50, 1.47},
        {1.50, 1.48},
        {1.50, 1.49},
        {1.50, 1.495},
        {1.50, 1.50},
        {1.49, 1.50}};
    for (double[] pair : pairs) {
      RefractiveIndexAsphalteneScreening screen =
          new RefractiveIndexAsphalteneScreening(pair[0], pair[1]);
      String at =
          String.format(Locale.ROOT, "stability[oil=%.17g,onset=%.17g]", pair[0], pair[1]);
      report_stability(at, screen);
    }

    RefractiveIndexAsphalteneScreening oilOnly = new RefractiveIndexAsphalteneScreening();
    oilOnly.setRiOil(1.50);
    report_stability("stability[oil_only]", oilOnly);

    RefractiveIndexAsphalteneScreening onsetOnly = new RefractiveIndexAsphalteneScreening();
    onsetOnly.setRiOnset(1.47);
    report_stability("stability[onset_only]", onsetOnly);

    report_stability("stability[neither]", new RefractiveIndexAsphalteneScreening());

    System.out.println("# --- RefractiveIndexAsphalteneScreening.getCriticalDilutionRatio ---");
    double[] fractions = {0.0, 0.25, 0.5, 0.75, 1.0};
    for (double fraction : fractions) {
      RefractiveIndexAsphalteneScreening screen = new RefractiveIndexAsphalteneScreening();
      screen.setHeptaneFractionAtOnset(fraction);
      row(
          String.format(Locale.ROOT, "cdr[heptane=%.17g]", fraction),
          screen.getCriticalDilutionRatio());
    }
  }

  private static void setters() {
    System.out.println("# --- RefractiveIndexAsphalteneScreening setters ---");
    RefractiveIndexAsphalteneScreening api = new RefractiveIndexAsphalteneScreening();
    api.setApiGravity(35.0);
    row("api_to_density[api=35.0].density", api.getOilDensity());

    RefractiveIndexAsphalteneScreening density = new RefractiveIndexAsphalteneScreening();
    density.setOilDensity(850.0);
    row("density_to_ri[rho=850.0].ri", density.getRiOil());
  }

  public static void main(String[] args) {
    System.out.println("pvtsimulation/flowassurance screens at 0e34f48d");
    boundaries();
    screening();
    refractive_index_from_density();
    onset_from_sara();
    stability();
    setters();
  }
}

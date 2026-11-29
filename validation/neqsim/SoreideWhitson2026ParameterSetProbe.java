package neqsim.thermo.mixingrule;

// NeqSim's Burgoyne-Nielsen (2026) Soreide-Whitson parameter set, so azoth's two calcs have an
// oracle this repo re-runs.
//
//     javac -proc:none -cp neqsim-b40bb11.jar -d . SoreideWhitson2026ParameterSetProbe.java
//     java -cp .:neqsim-b40bb11.jar neqsim.thermo.mixingrule.SoreideWhitson2026ParameterSetProbe \
//         > captures/soreide_whitson_2026_probe.tsv
//
// **The class and its methods are package-private**, which is why this probe declares NeqSim's
// own package and is compiled with `-d .` (the same construction as the wax, PC-SAFT and
// water-dew-point probes). The upstream test reads the same methods from the same package.
//
// The four conditions and the eight gases are the upstream test's own grid. Its expected 4x8
// matrix is reproduced here at full precision, and the derivative rows print the analytic
// first and second derivatives beside the centered finite differences the upstream test uses,
// so the capture carries both sides of that check.
//
// Units: kij is dimensionless, dkij_dt is 1/K, d2kij_dt2 is 1/K^2, temperature is K and the
// salinity is mol/kg water. The non-aqueous values are the published constants, one per gas.

public class SoreideWhitson2026ParameterSetProbe {

  private static final String[] GASES = {"CO2", "H2S", "methane", "nitrogen", "hydrogen", "ethane",
      "propane", "n-butane"};

  private static final double[][] CONDITIONS = {{353.15, 0.0}, {423.15, 0.0}, {353.15, 2.0},
      {473.15, 4.0}};

  public static void main(String[] args) {
    System.out.println(
        "# azoth SoreideWhitson2026ParameterSetProbe - NeqSim's thermo.mixingrule.SoreideWhitson2026ParameterSet at b40bb113.");
    System.out.println("# kij dimensionless; dkij_dt 1/K; d2kij_dt2 1/K^2; temperature K; salinity mol/kg.");
    System.out.println("# The four conditions and eight gases are the upstream test's grid.");

    System.out.println();
    System.out.println("# Aqueous kij and its first and second temperature derivatives");
    for (double[] condition : CONDITIONS) {
      double temperature = condition[0];
      double salinity = condition[1];
      for (String gas : GASES) {
        String key = "aqueous." + gas + "." + temperature + "." + salinity;
        row(key + ".kij",
            SoreideWhitson2026ParameterSet.aqueousKij(gas, "water", temperature, salinity));
        row(key + ".dkij_dt",
            SoreideWhitson2026ParameterSet.aqueousKijdT(gas, "water", temperature, salinity));
        row(key + ".d2kij_dt2",
            SoreideWhitson2026ParameterSet.aqueousKijdTdT(gas, "water", temperature, salinity));
      }
    }

    System.out.println();
    System.out.println("# Analytic derivatives beside the centered finite differences at 335 K, 1.75 mol/kg");
    double temperature = 335.0;
    double salinity = 1.75;
    double firstStep = 1.0e-3;
    double secondStep = 2.0e-2;
    for (String gas : GASES) {
      double center = SoreideWhitson2026ParameterSet.aqueousKij(gas, "water", temperature, salinity);
      double forwardFirst = SoreideWhitson2026ParameterSet.aqueousKij(gas, "water",
          temperature + firstStep, salinity);
      double backwardFirst = SoreideWhitson2026ParameterSet.aqueousKij(gas, "water",
          temperature - firstStep, salinity);
      double finiteFirst = (forwardFirst - backwardFirst) / (2.0 * firstStep);
      double forwardSecond = SoreideWhitson2026ParameterSet.aqueousKij(gas, "water",
          temperature + secondStep, salinity);
      double backwardSecond = SoreideWhitson2026ParameterSet.aqueousKij(gas, "water",
          temperature - secondStep, salinity);
      double finiteSecond = (forwardSecond - 2.0 * center + backwardSecond)
          / (secondStep * secondStep);

      String key = "derivative." + gas;
      row(key + ".dkij_dt",
          SoreideWhitson2026ParameterSet.aqueousKijdT(gas, "water", temperature, salinity));
      row(key + ".dkij_dt_fd", finiteFirst);
      row(key + ".d2kij_dt2",
          SoreideWhitson2026ParameterSet.aqueousKijdTdT(gas, "water", temperature, salinity));
      row(key + ".d2kij_dt2_fd", finiteSecond);
    }

    System.out.println();
    System.out.println("# Published non-aqueous constants, one per supported water-gas pair");
    for (String gas : GASES) {
      row("non_aqueous." + gas + ".kij",
          SoreideWhitson2026ParameterSet.nonAqueousKij(gas, "water"));
    }

    System.out.println();
    System.out.println("# Pair routing: the eight supported pairs true, two unsupported false");
    for (String gas : GASES) {
      row("supports." + gas + "_water",
          SoreideWhitson2026ParameterSet.supportsWaterGasPair(gas, "water") ? "true" : "false");
    }
    row("supports.n_pentane_water",
        SoreideWhitson2026ParameterSet.supportsWaterGasPair("n-pentane", "water") ? "true"
            : "false");
    row("supports.methane_ethane",
        SoreideWhitson2026ParameterSet.supportsWaterGasPair("methane", "ethane") ? "true"
            : "false");
  }

  private static void row(String key, double value) {
    System.out.println(key + " = " + value);
  }

  private static void row(String key, String value) {
    System.out.println(key + " = " + value);
  }
}

import java.util.Locale;
import java.util.Map;
import neqsim.thermo.util.sulfur.SulfurThermodynamics;
import neqsim.thermo.util.sulfur.SulfurThermodynamics.SpeciesData;

// `SulfurThermodynamics`, every public static.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar SulfurThermodynamicsProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar SulfurThermodynamicsProbe \
//         > captures/sulfur_thermodynamics_probe.tsv
//
// The allotropes are an ideal reacting mixture of S2-S8 on the NIST-JANAF basis; S8 uses
// the Shomate Cp integrated from 298.15 K with the temperature clamped to [298, 6000] K.
// The vapour-pressure table is 17 anchors from Meyer (1976) over 312.15-1308.15 K,
// interpolated linearly in ln(P) against 1/T. Bar is printed beside Pa and kJ beside J.
// A state the class throws on is printed `REFUSED` with its message.

public class SulfurThermodynamicsProbe {
  private interface Call {
    double evaluate();
  }

  private static void print(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (IllegalArgumentException error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s%n", key, error.getMessage());
    }
  }

  public static void main(String[] args) {
    for (int atoms = 2; atoms <= 8; atoms++) {
      SpeciesData species = SulfurThermodynamics.getSpeciesData(atoms);
      System.out.printf(Locale.ROOT, "species.%s\t%.17g\t%.17g\t%.17g%n", species.getName(),
          species.getEnthalpyJPerMolAt298K(), species.getEntropyJPerMolKAt298K(),
          species.getHeatCapacityJPerMolK());
    }

    double[] anchors = {312.15, 331.95, 354.25, 380.05, 414.15, 459.15, 518.05, 601.15, 717.76,
        768.15, 847.15, 917.15, 994.15, 1073.15, 1106.15, 1209.15, 1308.15};
    for (double temperature : anchors) {
      double bar = SulfurThermodynamics.calculateVapourPressureBar(temperature);
      System.out.printf(Locale.ROOT, "vapor_pressure.T_%.17g\t%.17g\t%.17g%n", temperature, bar,
          bar * 1.0e5);
    }
    double[] extraTemperatures = {423.15, 500.0, 1000.0};
    for (double temperature : extraTemperatures) {
      double bar = SulfurThermodynamics.calculateVapourPressureBar(temperature);
      System.out.printf(Locale.ROOT, "vapor_pressure.T_%.17g\t%.17g\t%.17g%n", temperature, bar,
          bar * 1.0e5);
    }
    for (double temperature : new double[] {300.0, 1309.0}) {
      print(String.format(Locale.ROOT, "vapor_pressure.T_%.17g", temperature),
          () -> SulfurThermodynamics.calculateVapourPressureBar(temperature));
    }

    double[] inverseTemperatures = {312.15, 423.15, 717.76, 1308.15};
    for (double temperature : inverseTemperatures) {
      double pressure = SulfurThermodynamics.calculateVapourPressureBar(temperature);
      // The table's own end anchors round a hair outside the inverse's closed range
      // (312.15 K gives 1.3332199999999981e-8 bar, below the 1.33322e-8 minimum), so the
      // class refuses an inversion of its own endpoint. The row records which.
      print(String.format(Locale.ROOT, "dew_point.inverse_T_%.17g_pbar_%.17g", temperature, pressure),
          () -> SulfurThermodynamics.calculateDewPointTemperatureK(pressure));
    }
    System.out.printf(Locale.ROOT, "dew_point.pbar_%.17g\t%.17g%n", 0.5,
        SulfurThermodynamics.calculateDewPointTemperatureK(0.5));
    for (double pressure : new double[] {1.0e-9, 300.0}) {
      print(String.format(Locale.ROOT, "dew_point.pbar_%.17g", pressure),
          () -> SulfurThermodynamics.calculateDewPointTemperatureK(pressure));
    }

    double[][] distributionStates = {{450.0, 1.0}, {1200.0, 1.0}, {800.0, 0.01}, {800.0, 10.0},
        {250.0, 1.0}, {6500.0, 1.0}};
    for (double[] state : distributionStates) {
      Map<String, Double> fractions =
          SulfurThermodynamics.calculateAllotropeMoleFractions(state[0], state[1]);
      System.out.printf(Locale.ROOT,
          "distribution.T_%.17g_pbar_%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g%n",
          state[0], state[1], fractions.get("S2"), fractions.get("S3"), fractions.get("S4"),
          fractions.get("S5"), fractions.get("S6"), fractions.get("S7"), fractions.get("S8"),
          SulfurThermodynamics.calculateMeanSulfurAtomsPerMolecule(state[0], state[1]));
    }

    for (double temperature : new double[] {298.0, 500.0, 1000.0, 6000.0}) {
      System.out.printf(Locale.ROOT, "s8_cp.T_%.17g\t%.17g%n", temperature,
          SulfurThermodynamics.calculateS8IdealGasHeatCapacityJPerMolK(temperature));
    }
    for (double temperature : new double[] {297.0, 6001.0}) {
      print(String.format(Locale.ROOT, "s8_cp.T_%.17g", temperature),
          () -> SulfurThermodynamics.calculateS8IdealGasHeatCapacityJPerMolK(temperature));
    }
  }
}

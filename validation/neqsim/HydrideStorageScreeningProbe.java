import java.util.Locale;
import neqsim.thermo.util.hydrogen.HydrideStorageScreening;

// `HydrideStorageScreening`, every public static that takes an argument.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar HydrideStorageScreeningProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar HydrideStorageScreeningProbe > captures/hydride_screening_probe.tsv
//
// The class converts formula-unit stoichiometry and crystallographic cell volume to a
// gravimetric percent and a volumetric g/L, and relates a solid hydride's desorption
// enthalpy and entropy to the equilibrium hydrogen fugacity and temperature at the class's
// 1-bara standard state. The gravimetric row is printed in percent (the class's own unit;
// the spec publishes the fraction) and the volumetric row in g/L (numerically kg/m3). The
// two inverses are printed in the class's bar. A state the class throws on is `REFUSED`
// with its message.

public class HydrideStorageScreeningProbe {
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
    double[][] gravimetric = {{17.75, 3}, {24.305, 2}, {432.24, 6}, {54.0, 4}, {103.9, 2}};
    for (double[] row : gravimetric) {
      final double host = row[0];
      final int atoms = (int) row[1];
      print(String.format(Locale.ROOT, "gravimetric.host_%.17g_atoms_%d", host, atoms),
          () -> HydrideStorageScreening.gravimetricCapacityPercent(host, atoms));
    }
    print("gravimetric.zero_host", () -> HydrideStorageScreening.gravimetricCapacityPercent(0.0, 3));
    print("gravimetric.nan_host", () -> HydrideStorageScreening.gravimetricCapacityPercent(Double.NaN, 3));
    print("gravimetric.infinite_host",
        () -> HydrideStorageScreening.gravimetricCapacityPercent(Double.POSITIVE_INFINITY, 3));
    print("gravimetric.zero_atoms", () -> HydrideStorageScreening.gravimetricCapacityPercent(17.75, 0));
    print("gravimetric.negative_atoms", () -> HydrideStorageScreening.gravimetricCapacityPercent(17.75, -1));

    double[][] volumetric = {{3, 1, 29.45}, {3, 2, 29.45}, {2, 2, 61.40}, {6, 1, 86.70},
        {4, 2, 213.0}};
    for (double[] row : volumetric) {
      final int atoms = (int) row[0];
      final int units = (int) row[1];
      final double volume = row[2];
      print(String.format(Locale.ROOT, "volumetric.atoms_%d_units_%d_V_%.17g", atoms, units, volume),
          () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(atoms, units, volume));
    }
    print("volumetric.zero_atoms",
        () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(0, 1, 29.45));
    print("volumetric.zero_units",
        () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(3, 0, 29.45));
    print("volumetric.negative_units",
        () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(3, -1, 29.45));
    print("volumetric.zero_volume",
        () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(3, 1, 0.0));
    print("volumetric.nan_volume",
        () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(3, 1, Double.NaN));
    print("volumetric.infinite_volume",
        () -> HydrideStorageScreening.volumetricHydrogenDensityGPerL(3, 1, Double.POSITIVE_INFINITY));

    double[][] systems = {{130.7, 457.7 * 130.7}, {135.0, 75000.0}, {90.0, 40000.0}};
    double[] temperatures = {300.0, 400.0, 500.0, 600.0, 700.0};
    double[] fugacities = {0.1, 1.0, 10.0, 100.0};
    for (double[] system : systems) {
      final double entropy = system[0];
      final double enthalpy = system[1];
      for (double temperature : temperatures) {
        final double t = temperature;
        print(String.format(Locale.ROOT, "gibbs.T_%.17g_f_1_H_%.17g_S_%.17g", t, enthalpy, entropy),
            () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(t, 1.0, enthalpy, entropy));
        print(String.format(Locale.ROOT, "equilibrium_fugacity.T_%.17g_H_%.17g_S_%.17g", t, enthalpy,
            entropy), () -> HydrideStorageScreening.equilibriumFugacityBar(t, enthalpy, entropy));
      }
      for (double fugacity : fugacities) {
        final double f = fugacity;
        print(String.format(Locale.ROOT, "equilibrium_temperature.f_%.17g_H_%.17g_S_%.17g", f, enthalpy,
            entropy), () -> HydrideStorageScreening.equilibriumTemperatureK(f, enthalpy, entropy));
      }
    }

    // The class's own test state: the equilibrium temperature at 1 bar is 457.7 K and the
    // Gibbs energy there is zero; at 10 bar it is positive.
    final double entropy = 130.7;
    final double enthalpy = 457.7 * 130.7;
    print("test.gibbs_at_457.7_10bar",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(457.7, 10.0, enthalpy, entropy));
    print("test.temperature_at_10bar",
        () -> HydrideStorageScreening.equilibriumTemperatureK(10.0, enthalpy, entropy));

    // The overflow edge: S - H/T large enough that exp() leaves the finite range.
    print("equilibrium_fugacity.overflow",
        () -> HydrideStorageScreening.equilibriumFugacityBar(1000.0, 1000.0, 7000.0));
    // The underflow edge: exp() reaches zero.
    print("equilibrium_fugacity.underflow",
        () -> HydrideStorageScreening.equilibriumFugacityBar(10.0, 75000.0, 135.0));
    // The denominator edge: S - R ln(f) is not positive at 1e10 bar.
    print("equilibrium_temperature.no_root",
        () -> HydrideStorageScreening.equilibriumTemperatureK(1.0e10, 60000.0, 130.7));

    print("gibbs.zero_temperature",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(0.0, 1.0, enthalpy, entropy));
    print("gibbs.nan_temperature",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(Double.NaN, 1.0, enthalpy, entropy));
    print("gibbs.infinite_temperature",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(Double.POSITIVE_INFINITY, 1.0,
            enthalpy, entropy));
    print("gibbs.zero_fugacity",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(300.0, 0.0, enthalpy, entropy));
    print("gibbs.nan_fugacity",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(300.0, Double.NaN, enthalpy,
            entropy));
    print("gibbs.infinite_fugacity",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(300.0, Double.POSITIVE_INFINITY,
            enthalpy, entropy));
    print("gibbs.zero_enthalpy",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(300.0, 1.0, 0.0, entropy));
    print("gibbs.nan_entropy",
        () -> HydrideStorageScreening.desorptionGibbsEnergyJPerMolH2(300.0, 1.0, enthalpy, Double.NaN));

    print("equilibrium_fugacity.zero_temperature",
        () -> HydrideStorageScreening.equilibriumFugacityBar(0.0, enthalpy, entropy));
    print("equilibrium_fugacity.infinite_temperature",
        () -> HydrideStorageScreening.equilibriumFugacityBar(Double.POSITIVE_INFINITY, enthalpy, entropy));
    print("equilibrium_temperature.zero_fugacity",
        () -> HydrideStorageScreening.equilibriumTemperatureK(0.0, enthalpy, entropy));
    print("equilibrium_temperature.nan_fugacity",
        () -> HydrideStorageScreening.equilibriumTemperatureK(Double.NaN, enthalpy, entropy));
    print("equilibrium_temperature.zero_enthalpy",
        () -> HydrideStorageScreening.equilibriumTemperatureK(1.0, 0.0, entropy));
  }
}

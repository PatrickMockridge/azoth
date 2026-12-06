import java.util.Locale;
import neqsim.thermo.util.amines.AmineHeatOfAbsorption;
import neqsim.thermo.util.amines.AmineHeatOfAbsorption.AmineType;
import neqsim.thermo.util.amines.AmineKentEisenberg;

// `AmineKentEisenberg` and `AmineHeatOfAbsorption`, every public member that produces a number.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AmineProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar AmineProbe > captures/amine_probe.tsv
//
// `AmineKentEisenberg` gives the amine molarity of an aqueous solution and the
// Kent-Eisenberg equilibrium CO2 partial pressure over a loaded solution. The two
// statics are the whole public surface. `AmineHeatOfAbsorption` gives the differential
// CO2 and H2S heats and the 50-step integral total heat per mole of amine. A state the
// class throws on is `REFUSED` with its message; a state it computes with NaN or an
// infinity is printed as the class answers it.

public class AmineProbe {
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

  private static void heat(String key, AmineType type, double concentration, double loading,
      double temperature, String member) {
    AmineHeatOfAbsorption calc = new AmineHeatOfAbsorption(type, concentration, loading, temperature);
    Call call = member.equals("co2") ? calc::calcHeatOfAbsorptionCO2
        : member.equals("h2s") ? calc::calcHeatOfAbsorptionH2S : calc::calcTotalHeatReleased;
    print(key, call);
  }

  public static void main(String[] args) {
    // The molarity helper: the class's linear solution-density estimate.
    double[][] molarityRows = {{0.0, 61.08}, {0.3, 61.08}, {0.5, 61.08}, {0.3, 105.14},
        {0.5, 105.14}, {0.3, 119.16}, {0.5, 119.16}, {0.9, 119.16}, {0.3, 18.015},
        {1.0, 61.08}, {0.0, 119.16}};
    for (double[] row : molarityRows) {
      final double fraction = row[0];
      final double molarMass = row[1];
      print(String.format(Locale.ROOT, "molarity.w_%.17g_M_%.17g", fraction, molarMass),
          () -> AmineKentEisenberg.amineMolarity(fraction, molarMass));
    }
    print("molarity.nan_fraction",
        () -> AmineKentEisenberg.amineMolarity(Double.NaN, 119.16));
    print("molarity.infinite_fraction",
        () -> AmineKentEisenberg.amineMolarity(Double.POSITIVE_INFINITY, 119.16));
    print("molarity.zero_molar_mass",
        () -> AmineKentEisenberg.amineMolarity(0.5, 0.0));
    print("molarity.negative_molar_mass",
        () -> AmineKentEisenberg.amineMolarity(0.5, -119.16));

    // Kent-Eisenberg CO2 partial pressure: the upstream test's hardcoded molarities.
    AmineKentEisenberg.AmineType[] solubilityTypes = {AmineKentEisenberg.AmineType.MEA, AmineKentEisenberg.AmineType.DEA,
        AmineKentEisenberg.AmineType.MDEA};
    double[] molarities = {5.0, 4.7, 4.28};
    double[] loadings = {0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.8};
    for (int t = 0; t < solubilityTypes.length; t++) {
      final AmineKentEisenberg.AmineType type = solubilityTypes[t];
      final double molarity = molarities[t];
      for (double loading : loadings) {
        final double l = loading;
        print(String.format(Locale.ROOT, "partial_pressure.%s_m_%.17g_T_%.17g_l_%.17g",
            type, molarity, 313.15, l),
            () -> AmineKentEisenberg.partialPressureCO2Bara(type, 313.15, molarity, l));
      }
    }
    double[] temperatures = {273.15, 298.15, 313.15, 353.15, 373.15};
    for (int t = 0; t < solubilityTypes.length; t++) {
      final AmineKentEisenberg.AmineType type = solubilityTypes[t];
      final double molarity = molarities[t];
      for (double temperature : temperatures) {
        final double temp = temperature;
        print(String.format(Locale.ROOT, "partial_pressure.%s_m_%.17g_T_%.17g_l_%.17g", type,
            molarity, temp, 0.4),
            () -> AmineKentEisenberg.partialPressureCO2Bara(type, temp, molarity, 0.4));
      }
    }
    print("partial_pressure.negative_loading",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, 313.15, 5.0, -0.1));
    print("partial_pressure.zero_temperature",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, 0.0, 5.0, 0.4));
    print("partial_pressure.negative_temperature",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, -1.0, 5.0, 0.4));
    print("partial_pressure.zero_molarity",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, 313.15, 0.0, 0.4));
    print("partial_pressure.negative_molarity",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, 313.15, -5.0, 0.4));
    print("partial_pressure.nan_temperature",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, Double.NaN, 5.0, 0.4));
    print("partial_pressure.infinite_loading",
        () -> AmineKentEisenberg.partialPressureCO2Bara(AmineKentEisenberg.AmineType.MEA, 313.15, 5.0,
            Double.POSITIVE_INFINITY));
    print("partial_pressure.null_type",
        () -> AmineKentEisenberg.partialPressureCO2Bara(null, 313.15, 5.0, 0.4));

    // The differential CO2 heat: every type, the two kinks, and a temperature sweep.
    AmineType[] heatTypes = {AmineType.MEA, AmineType.DEA, AmineType.MDEA, AmineType.AMDEA};
    double[] concentrations = {0.1, 0.3, 0.5};
    double[] heatLoadings = {0.0, 0.1, 0.2, 0.3, 0.35, 0.4, 0.5, 0.8};
    double[] heatTemperatures = {298.15, 313.15, 353.15};
    for (AmineType type : heatTypes) {
      for (double concentration : concentrations) {
        for (double temperature : heatTemperatures) {
          for (double loading : heatLoadings) {
            heat(String.format(Locale.ROOT, "co2_heat.%s_w_%.17g_T_%.17g_l_%.17g", type,
                concentration, temperature, loading), type, concentration, loading, temperature,
                "co2");
          }
        }
      }
    }
    double[] sweepTemperatures = {273.15, 298.15, 313.15, 353.15, 373.15};
    for (AmineType type : heatTypes) {
      for (double temperature : sweepTemperatures) {
        heat(String.format(Locale.ROOT, "co2_heat.%s_w_0.3_T_%.17g_l_0.4", type, temperature),
            type, 0.3, 0.4, temperature, "co2");
      }
    }
    heat("co2_heat.nan_loading", AmineType.MEA, 0.3, Double.NaN, 313.15, "co2");
    heat("co2_heat.nan_concentration", AmineType.MEA, Double.NaN, 0.4, 313.15, "co2");
    heat("co2_heat.nan_temperature", AmineType.MEA, 0.3, 0.4, Double.NaN, "co2");
    heat("co2_heat.infinite_temperature", AmineType.MEA, 0.3, 0.4,
        Double.POSITIVE_INFINITY, "co2");

    // The H2S heat: temperature only, and no amine dependence.
    for (double temperature : sweepTemperatures) {
      heat(String.format(Locale.ROOT, "h2s_heat.T_%.17g", temperature), AmineType.MEA, 0.3, 0.4,
          temperature, "h2s");
    }
    heat("h2s_heat.nan_temperature", AmineType.MEA, 0.3, 0.4, Double.NaN, "h2s");
    heat("h2s_heat.infinite_temperature", AmineType.MEA, 0.3, 0.4,
        Double.POSITIVE_INFINITY, "h2s");

    // The total heat released: the 50-step midpoint integral per type and loading.
    double[] totalLoadings = {0.0, 0.1, 0.3, 0.4, 0.5, 0.8};
    for (AmineType type : heatTypes) {
      for (double concentration : new double[] {0.3, 0.5}) {
        for (double loading : totalLoadings) {
          heat(String.format(Locale.ROOT, "total_heat.%s_w_%.17g_T_313.15_l_%.17g", type,
              concentration, loading), type, concentration, loading, 313.15, "total");
        }
      }
      heat(String.format(Locale.ROOT, "total_heat.%s_w_0.3_T_353.15_l_0.4", type), type, 0.3,
          0.4, 353.15, "total");
    }
    heat("total_heat.nan_loading", AmineType.MEA, 0.3, Double.NaN, 313.15, "total");
    heat("total_heat.infinite_loading", AmineType.MEA, 0.3, Double.POSITIVE_INFINITY, 313.15,
        "total");
  }
}

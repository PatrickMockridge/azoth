import java.util.Locale;
import neqsim.thermo.util.hydrogen.ParaOrthoH2Correction;
import neqsim.thermo.util.hydrogen.ParaOrthoH2Correction.ConversionCatalyst;

// `ParaOrthoH2Correction`, every public static that takes an argument.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ParaOrthoH2CorrectionProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar ParaOrthoH2CorrectionProbe > captures/para_ortho_h2_probe.tsv
//
// The class builds the rigid-rotor partition function of para (even J) and ortho (odd J)
// hydrogen, weighted three to one by nuclear spin, and derives the equilibrium para
// fraction, the conversion heat between two compositions, the equilibrium and frozen
// rotational Cp, a bounded thermal-conductivity correction and a first-order equilibration
// time for four catalyst families. `NONE` carries an infinite reference time and prints
// `Infinity`. A state the class throws on is `REFUSED` with its message.

public class ParaOrthoH2CorrectionProbe {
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
    System.out.printf(Locale.ROOT, "normal_para_fraction\t%.17g%n",
        ParaOrthoH2Correction.getNormalParaFraction());

    double[] temperatures = {10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 77.0, 90.0, 100.0, 120.0,
        150.0, 200.0, 293.15, 300.0, 1000.0};
    for (double temperature : temperatures) {
      final double t = temperature;
      print(String.format(Locale.ROOT, "para_fraction.T_%.17g", t),
          () -> ParaOrthoH2Correction.getEquilibriumParaFraction(t));
      print(String.format(Locale.ROOT, "ortho_fraction.T_%.17g", t),
          () -> ParaOrthoH2Correction.getEquilibriumOrthoFraction(t));
      print(String.format(Locale.ROOT, "normal_to_equilibrium_heat.T_%.17g", t),
          () -> ParaOrthoH2Correction.getNormalToEquilibriumHeatJPerKg(t));
      print(String.format(Locale.ROOT, "equilibrium_rotational_cp.T_%.17g", t),
          () -> ParaOrthoH2Correction.getEquilibriumRotationalCpJPerKgK(t));
      print(String.format(Locale.ROOT, "frozen_rotational_cp.T_%.17g", t),
          () -> ParaOrthoH2Correction.getFrozenNormalRotationalCpJPerKgK(t));
      print(String.format(Locale.ROOT, "cp_correction.T_%.17g", t),
          () -> ParaOrthoH2Correction.getCpCorrectionJPerKgK(t));
      print(String.format(Locale.ROOT, "conductivity.T_%.17g", t),
          () -> ParaOrthoH2Correction.getThermalConductivityCorrectionFactor(t));
    }

    double[] conversionTemperatures = {20.0, 77.0, 100.0};
    for (double temperature : conversionTemperatures) {
      final double t = temperature;
      final double equilibrium = ParaOrthoH2Correction.getEquilibriumParaFraction(t);
      double[][] pairs = {{0.25, equilibrium}, {0.25, 0.9}, {0.0, 1.0}, {0.5, 0.5}};
      for (double[] pair : pairs) {
        final double initial = pair[0];
        final double end = pair[1];
        print(String.format(Locale.ROOT, "conversion_heat.initial_%.17g_final_%.17g_T_%.17g", initial,
            end, t), () -> ParaOrthoH2Correction.getConversionHeatJPerKg(initial, end, t));
      }
    }

    double[][] conductivity = {{20.0, 0.25}, {20.0, 0.5}, {20.0, 1.0}, {77.0, 0.25},
        {77.0, 0.5}, {77.0, 1.0}, {120.0, 0.6}, {300.0, 0.25}};
    for (double[] row : conductivity) {
      final double t = row[0];
      final double fraction = row[1];
      print(String.format(Locale.ROOT, "conductivity.T_%.17g_para_%.17g", t, fraction),
          () -> ParaOrthoH2Correction.getThermalConductivityCorrectionFactor(t, fraction));
    }

    double[] timeTemperatures = {20.0, 77.0, 100.0, 300.0};
    for (ConversionCatalyst catalyst : ConversionCatalyst.values()) {
      for (double temperature : timeTemperatures) {
        final double t = temperature;
        print(String.format(Locale.ROOT, "equilibration_time.catalyst_%s_T_%.17g", catalyst, t),
            () -> ParaOrthoH2Correction.estimateEquilibrationTimeSeconds(t, catalyst));
      }
    }

    print("para_fraction.zero_temperature",
        () -> ParaOrthoH2Correction.getEquilibriumParaFraction(0.0));
    print("para_fraction.nan_temperature",
        () -> ParaOrthoH2Correction.getEquilibriumParaFraction(Double.NaN));
    print("para_fraction.infinite_temperature",
        () -> ParaOrthoH2Correction.getEquilibriumParaFraction(Double.POSITIVE_INFINITY));
    print("conversion_heat.negative_initial",
        () -> ParaOrthoH2Correction.getConversionHeatJPerKg(-0.1, 0.5, 77.0));
    print("conversion_heat.above_one_final",
        () -> ParaOrthoH2Correction.getConversionHeatJPerKg(0.25, 1.1, 77.0));
    print("conversion_heat.nan_initial",
        () -> ParaOrthoH2Correction.getConversionHeatJPerKg(Double.NaN, 0.5, 77.0));
    print("conversion_heat.infinite_final",
        () -> ParaOrthoH2Correction.getConversionHeatJPerKg(0.25, Double.POSITIVE_INFINITY, 77.0));
    print("conversion_heat.zero_temperature",
        () -> ParaOrthoH2Correction.getConversionHeatJPerKg(0.25, 0.5, 0.0));
    print("conductivity.negative_para",
        () -> ParaOrthoH2Correction.getThermalConductivityCorrectionFactor(77.0, -0.1));
    print("conductivity.nan_para",
        () -> ParaOrthoH2Correction.getThermalConductivityCorrectionFactor(77.0, Double.NaN));
    print("equilibration_time.zero_temperature",
        () -> ParaOrthoH2Correction.estimateEquilibrationTimeSeconds(0.0,
            ConversionCatalyst.ACTIVATED_CHARCOAL));
    print("equilibration_time.nan_temperature",
        () -> ParaOrthoH2Correction.estimateEquilibrationTimeSeconds(Double.NaN,
            ConversionCatalyst.ACTIVATED_CHARCOAL));
    print("equilibration_time.null_catalyst",
        () -> ParaOrthoH2Correction.estimateEquilibrationTimeSeconds(77.0, null));
  }
}

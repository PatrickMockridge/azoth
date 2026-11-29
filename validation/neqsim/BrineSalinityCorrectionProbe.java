// The Batzle-Wang brine/fresh ratios `BrineSalinityCorrection` exposes.
//
//     javac -proc:none -cp neqsim-b40bb11.jar BrineSalinityCorrectionProbe.java
//     java -cp .:neqsim-b40bb11.jar BrineSalinityCorrectionProbe > captures/brine_salinity_correction_probe.tsv
//
// `densityRatio` and its two finite-difference derivatives take T [K], P [bara] and the
// NaCl mass fraction [kg/kg solution]. `viscosityRatio` takes T [K] and the fraction.
// `massFractionFromConcentration` takes mg/L of solution, T [K], P [bara] and inverts the
// brine density. The pressure derivative is reported in 1/Pa and the temperature one in
// 1/K; the port exposes the two ratios and cites the derivatives by name.

import java.util.Locale;
import neqsim.thermo.util.steam.BrineSalinityCorrection;

public class BrineSalinityCorrectionProbe {
  private static final double[] TEMPERATURES = {273.15, 323.15, 373.15, 473.15, 623.15};
  private static final double[] PRESSURES_BARA = {10.0, 50.0, 100.0, 500.0, 1000.0};
  private static final double[] SALINITIES = {0.0, 0.05, 0.1, 0.2, 0.35};
  private static final double[] VISCOSITY_TEMPERATURES = {263.15, 273.15, 323.15, 373.15, 473.15};
  private static final double[] CONCENTRATIONS_MG_PER_L = {0.0, 1000.0, 35000.0, 100000.0, 350000.0};

  public static void main(String[] args) {
    for (int i = 0; i < TEMPERATURES.length; i++) {
      for (int j = 0; j < PRESSURES_BARA.length; j++) {
        for (int k = 0; k < SALINITIES.length; k++) {
          String tag = String.format(Locale.ROOT, "ratio_%02d_%02d_%02d", i, j, k);
          double temperature = TEMPERATURES[i];
          double pressure = PRESSURES_BARA[j];
          double salinity = SALINITIES[k];
          line(tag + "_temperature_K", temperature);
          line(tag + "_pressure_bara", pressure);
          line(tag + "_salinity_kg_per_kg", salinity);
          line(tag + "_density_ratio",
              BrineSalinityCorrection.densityRatio(temperature, pressure, salinity));
          line(tag + "_density_ratio_dP_per_Pa",
              BrineSalinityCorrection.densityRatioPressureDerivative(temperature, pressure, salinity));
          line(tag + "_density_ratio_dT_per_K",
              BrineSalinityCorrection.densityRatioTemperatureDerivative(temperature, pressure, salinity));
        }
      }
    }

    for (int i = 0; i < VISCOSITY_TEMPERATURES.length; i++) {
      for (int k = 0; k < SALINITIES.length; k++) {
        String tag = String.format(Locale.ROOT, "viscosity_%02d_%02d", i, k);
        line(tag + "_temperature_K", VISCOSITY_TEMPERATURES[i]);
        line(tag + "_salinity_kg_per_kg", SALINITIES[k]);
        line(tag + "_viscosity_ratio",
            BrineSalinityCorrection.viscosityRatio(VISCOSITY_TEMPERATURES[i], SALINITIES[k]));
      }
    }

    for (int i = 0; i < CONCENTRATIONS_MG_PER_L.length; i++) {
      String tag = String.format(Locale.ROOT, "concentration_%02d", i);
      line(tag + "_mg_per_l", CONCENTRATIONS_MG_PER_L[i]);
      line(tag + "_mass_fraction",
          BrineSalinityCorrection.massFractionFromConcentration(CONCENTRATIONS_MG_PER_L[i], 298.15, 1.01325));
    }

    refused("salinity_above", 0, 298.15, 50.0, 0.351);
    refused("concentration_negative", 1, -1.0, 298.15, 1.01325);
    refused("concentration_result_above", 1, 1.0e9, 298.15, 1.01325);
  }

  private static void refused(String tag, int kind, double a, double b, double c) {
    try {
      if (kind == 0) {
        BrineSalinityCorrection.densityRatio(a, b, c);
      } else {
        BrineSalinityCorrection.massFractionFromConcentration(a, b, c);
      }
      line("refused_" + tag, 0);
    } catch (IllegalArgumentException expected) {
      line("refused_" + tag, 1);
    }
  }

  private static void line(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }
}

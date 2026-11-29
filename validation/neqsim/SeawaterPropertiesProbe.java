// The IAPWS-08 saline Gibbs surface `SeawaterProperties` evaluates on top of IF97.
//
//     javac -proc:none -cp neqsim-b40bb11.jar SeawaterPropertiesProbe.java
//     java -cp .:neqsim-b40bb11.jar SeawaterPropertiesProbe > captures/seawater_properties_probe.tsv
//
// Units are the class's own: temperature K, pressure bara, salinity g/kg solution.
// Every derivative with temperatureOrder + pressureOrder <= 2 is printed, because the
// port's enthalpy and heat capacity are `g - T g_T` and `-T g_TT`, and the phase model
// reads the second derivatives for cv and the sound speed. The state set includes the
// AN5-13 Table A1 checks, the zero-salinity branch, the reference-range edges, and the
// concentrated high-temperature point whose pressure derivatives are extrapolations.

import java.util.Locale;
import neqsim.thermo.util.steam.SeawaterProperties;

public class SeawaterPropertiesProbe {
  private static final double[][] STATES = {
      {273.15, 1.01325, 35.16504},
      {298.15, 5.0, 35.0},
      {298.15, 50.0, 35.0},
      {353.0, 1.01325, 100.0},
      {298.15, 1.01325, 0.0},
      {313.0, 1.01325, 42.0},
      {313.1, 1.01325, 42.0},
      {278.15, 1.01325, 35.0},
      {278.15, 5.0, 35.0},
      {278.15, 50.0, 35.0},
      {308.15, 1.01325, 35.0},
      {308.15, 5.0, 35.0},
      {308.15, 50.0, 35.0}};

  public static void main(String[] args) {
    for (int state = 0; state < STATES.length; state++) {
      double[] row = STATES[state];
      double temperature = row[0];
      double pressure = row[1];
      double salinity = row[2];
      String tag = String.format(Locale.ROOT, "state_%02d", state);
      line(tag + "_temperature_K", temperature);
      line(tag + "_pressure_bara", pressure);
      line(tag + "_salinity_g_per_kg", salinity);
      line(tag + "_reference_range", SeawaterProperties.isWithinPressureReferenceRange(temperature, salinity) ? 1 : 0);
      for (int i = 0; i <= 2; i++) {
        for (int j = 0; j <= 2 - i; j++) {
          line(tag + "_saline_gibbs_d" + i + "_d" + j,
              SeawaterProperties.salineGibbsDerivative(temperature, pressure, salinity, i, j));
          line(tag + "_gibbs_d" + i + "_d" + j,
              SeawaterProperties.gibbsDerivative(temperature, pressure, salinity, i, j));
        }
      }
      line(tag + "_specific_enthalpy_J_per_kg",
          SeawaterProperties.specificEnthalpy(temperature, pressure, salinity));
      line(tag + "_specific_heat_capacity_J_per_kgK",
          SeawaterProperties.specificHeatCapacity(temperature, pressure, salinity));
    }

    refused("temperature_below", 273.14, 1.01325, 35.0, 0, 0);
    refused("temperature_above", 353.01, 1.01325, 35.0, 0, 0);
    refused("pressure_below", 298.15, 0.99, 35.0, 0, 0);
    refused("pressure_above", 298.15, 120.01, 35.0, 0, 0);
    refused("salinity_negative", 298.15, 1.01325, -1e-9, 0, 0);
    refused("salinity_above", 298.15, 1.01325, 120.01, 0, 0);
    refused("derivative_order_negative", 298.15, 1.01325, 35.0, -1, 0);
    refused("derivative_order_sum", 298.15, 1.01325, 35.0, 1, 2);
  }

  private static void refused(String tag, double temperature, double pressure, double salinity, int i, int j) {
    try {
      SeawaterProperties.salineGibbsDerivative(temperature, pressure, salinity, i, j);
      line("refused_" + tag, 0);
    } catch (IllegalArgumentException expected) {
      line("refused_" + tag, 1);
    }
  }

  private static void line(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }
}

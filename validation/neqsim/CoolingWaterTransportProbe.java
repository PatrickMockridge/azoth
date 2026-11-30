// The pure-water and seawater transport references in `CoolingWaterTransport`.
//
//     javac -proc:none -cp neqsim-b40bb11.jar CoolingWaterTransportProbe.java
//     java -cp .:neqsim-b40bb11.jar CoolingWaterTransportProbe > captures/cooling_water_transport_probe.tsv
//
// `waterViscosity`/`waterConductivity` take T [K] and the pure-water density [kg/m3].
// `viscosity`/`conductivity` take T [K], P [bara] and salinity [g/kg solution], and derive
// the pure-water density from `Iapws_if97.v_pt(P/10, T)`. The increment takes P [MPa].
// The published checks are R12-08/R15-11 Table 4 and IAPWS G10-15 Table 2.

import java.util.Locale;
import neqsim.thermo.util.steam.CoolingWaterTransport;
import neqsim.thermo.util.steam.Iapws_if97;

public class CoolingWaterTransportProbe {
  private static final double[][] INCREMENT_ROWS = {
      {293.15, 0.1, 35.0, -0.004186040},
      {293.15, 120.0, 35.0, -0.004317350},
      {333.15, 0.1, 35.0, -0.004124057},
      {333.15, 120.0, 35.0, -0.004264405},
      {293.15, 0.1, 100.0, -0.013819821},
      {373.15, 1.0, 100.0, -0.013094107},
      {293.15, 0.1, 120.0, -0.017005302},
      {293.15, 120.0, 120.0, -0.020194816},
      {333.15, 120.0, 120.0, -0.019722469}};

  private static final double[][] SEAWATER = {
      {288.15, 3.0, 35.0},
      {293.15, 5.0, 35.0},
      {353.0, 120.0, 120.0},
      {298.15, 1.01325, 0.0},
      {298.15, 1.01325, 120.0}};

  public static void main(String[] args) {
    line("water_viscosity_298_998", CoolingWaterTransport.waterViscosity(298.15, 998.0));
    line("water_viscosity_expected_298_998", 889.735100e-6);
    line("water_viscosity_298_1200", CoolingWaterTransport.waterViscosity(298.15, 1200.0));
    line("water_viscosity_expected_298_1200", 1437.649467e-6);
    line("water_conductivity_298_998", CoolingWaterTransport.waterConductivity(298.15, 998.0));
    line("water_conductivity_expected_298_998", 0.607712868);
    line("water_conductivity_298_1200", CoolingWaterTransport.waterConductivity(298.15, 1200.0));
    line("water_conductivity_expected_298_1200", 0.799038144);

    for (int row = 0; row < INCREMENT_ROWS.length; row++) {
      double[] data = INCREMENT_ROWS[row];
      String tag = String.format(Locale.ROOT, "increment_%02d", row);
      line(tag + "_temperature_K", data[0]);
      line(tag + "_pressure_MPa", data[1]);
      line(tag + "_salinity_g_per_kg", data[2]);
      line(tag + "_value", CoolingWaterTransport.seawaterConductivityIncrement(data[0], data[1], data[2]));
      line(tag + "_expected", data[3]);
    }

    for (int state = 0; state < SEAWATER.length; state++) {
      double[] data = SEAWATER[state];
      String tag = String.format(Locale.ROOT, "seawater_%02d", state);
      double density = 1.0 / Iapws_if97.v_pt(data[1] / 10.0, data[0]);
      line(tag + "_temperature_K", data[0]);
      line(tag + "_pressure_bara", data[1]);
      line(tag + "_salinity_g_per_kg", data[2]);
      line(tag + "_reference_water_density_kg_per_m3", density);
      line(tag + "_viscosity_Pa_s", CoolingWaterTransport.viscosity(data[0], data[1], data[2]));
      line(tag + "_thermal_conductivity_W_per_mK",
          CoolingWaterTransport.conductivity(data[0], data[1], data[2]));
    }

    refused("water_temperature_below", 0, 260.0, 998.0, true);
    refused("water_density_below", 0, 298.15, 899.0, true);
    refused("water_density_above", 0, 298.15, 1201.0, true);
    refused("seawater_pressure_below", 1, 298.15, 0.2, 35.0);
    refused("seawater_salinity_above", 1, 298.15, 1.01325, 121.0);
    refused("increment_pressure_zero", 2, 298.15, 0.0, 35.0);
    refused("increment_pressure_above", 2, 298.15, 140.1, 35.0);
    refused("increment_salinity_above", 2, 298.15, 1.0, 170.1);
  }

  private static void refused(String tag, int kind, double a, double b, double c) {
    try {
      if (kind == 0) {
        CoolingWaterTransport.waterViscosity(a, b);
      } else if (kind == 1) {
        CoolingWaterTransport.viscosity(a, b, c);
      } else {
        CoolingWaterTransport.seawaterConductivityIncrement(a, b, c);
      }
      line("refused_" + tag, 0);
    } catch (IllegalArgumentException expected) {
      line("refused_" + tag, 1);
    }
  }

  private static void refused(String tag, int kind, double a, double b, boolean unused) {
    try {
      CoolingWaterTransport.waterViscosity(a, b);
      line("refused_" + tag, 0);
    } catch (IllegalArgumentException expected) {
      line("refused_" + tag, 1);
    }
  }

  private static void line(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }
}

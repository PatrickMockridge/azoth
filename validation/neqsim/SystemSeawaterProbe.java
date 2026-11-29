// The `SystemSeawater` utility fluid: IF97 water plus the IAPWS-08 saline Gibbs energy.
//
//     javac -proc:none -cp neqsim-b40bb11.jar SystemSeawaterProbe.java
//     java -cp .:neqsim-b40bb11.jar SystemSeawaterProbe > captures/system_seawater_probe.tsv
//
// The nine-state grid is NeqSim's own independent-implementation check (iapws 1.5.5
// SeaWater, IF97=True); it is the port's density/enthalpy/cp oracle. The probe also prints
// the phase label, the stored-then-scaled molar volume, the volume, the transport
// properties and the default/setSalinity states.

import java.util.Locale;
import neqsim.thermo.system.SystemSeawater;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class SystemSeawaterProbe {
  private static final double[][] GRID = {
      {278.15, 1.01325, 35.0},
      {278.15, 5.0, 35.0},
      {278.15, 50.0, 35.0},
      {298.15, 1.01325, 35.0},
      {298.15, 5.0, 35.0},
      {298.15, 50.0, 35.0},
      {308.15, 1.01325, 35.0},
      {308.15, 5.0, 35.0},
      {308.15, 50.0, 35.0}};

  public static void main(String[] args) {
    for (int state = 0; state < GRID.length; state++) {
      double[] row = GRID[state];
      print(String.format(Locale.ROOT, "grid_%02d", state), row[0], row[1], row[2]);
    }

    SystemSeawater standard = new SystemSeawater();
    new ThermodynamicOperations(standard).TPflash();
    standard.initProperties();
    line("default_temperature_K", standard.getTemperature());
    line("default_pressure_bara", standard.getPressure());
    line("default_salinity_g_per_kg", standard.getSalinity());
    line("default_density_kg_per_m3", standard.getDensity("kg/m3"));
    line("default_enthalpy_J_per_kg", standard.getEnthalpy("J/kg"));

    SystemSeawater diluted = new SystemSeawater(298.15, 1.01325, 35.0);
    diluted.setSalinity(20.0);
    new ThermodynamicOperations(diluted).TPflash();
    diluted.initProperties();
    line("diluted_salinity_g_per_kg", diluted.getSalinity());
    line("diluted_density_kg_per_m3", diluted.getDensity("kg/m3"));
    line("diluted_enthalpy_J_per_kg", diluted.getEnthalpy("J/kg"));
    line("diluted_cp_J_per_kgK", diluted.getCp("J/kgK"));

    refused("temperature_below", 260.0, 3.0, 35.0);
    refused("pressure_below", 298.15, 0.2, 35.0);
    refused("salinity_nan", 298.15, 3.0, Double.NaN);
    refused("salinity_above", 298.15, 3.0, 121.0);
  }

  private static void print(String tag, double temperature, double pressure, double salinity) {
    SystemSeawater fluid = new SystemSeawater(temperature, pressure, salinity);
    new ThermodynamicOperations(fluid).TPflash();
    fluid.initProperties();
    line(tag + "_temperature_K", fluid.getTemperature());
    line(tag + "_pressure_bara", fluid.getPressure());
    line(tag + "_salinity_g_per_kg", fluid.getSalinity());
    line(tag + "_density_kg_per_m3", fluid.getDensity("kg/m3"));
    line(tag + "_enthalpy_J_per_kg", fluid.getEnthalpy("J/kg"));
    line(tag + "_cp_J_per_kgK", fluid.getCp("J/kgK"));
    line(tag + "_sound_speed_m_per_s", fluid.getPhase(0).getSoundSpeed());
    line(tag + "_z_factor", fluid.getZ());
    line(tag + "_phase_type", fluid.getPhase(0).getType().toString());
    line(tag + "_molar_volume_m3_per_mol", fluid.getPhase(0).getMolarVolume());
    line(tag + "_volume_m3", fluid.getPhase(0).getVolume("m3"));
    line(tag + "_viscosity_cP", fluid.getViscosity("cP"));
    line(tag + "_thermal_conductivity_W_per_mK", fluid.getThermalConductivity("W/mK"));
  }

  private static void refused(String tag, double temperature, double pressure, double salinity) {
    try {
      new SystemSeawater(temperature, pressure, salinity);
      line("refused_" + tag, 0);
    } catch (IllegalArgumentException expected) {
      line("refused_" + tag, 1);
    }
  }

  private static void line(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void line(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }
}

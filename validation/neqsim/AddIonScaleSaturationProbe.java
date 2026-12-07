// `AddIonToScaleSaturation`: the COMPSALT column names, the table it returns, the
// composition the dose leaves behind, and the Pitzer oracle the port is written against.
//
//     javac -proc:none -cp neqsim-588eeac.jar AddIonScaleSaturationProbe.java
//     java -cp .:neqsim-588eeac.jar AddIonScaleSaturationProbe > captures/add_ion_scale_saturation_probe.tsv
//
// The class reads `getActivityCoefficient` off the phase it is pointed at, so the phase
// model decides the numbers. The port's model is `eos.pitzer_phase`, so the oracle is a
// `SystemPitzer` brine. The electrolyte-CPA rows are kept as the record of the MEG refusal:
// at `588eeac` the Ksp-water columns are found and that table is populated, and the MEG
// state is refused by the reactive electrolyte-CPA balance guard.

import java.sql.ResultSet;
import java.sql.ResultSetMetaData;
import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemElectrolyteCPAstatoil;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPitzer;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.util.database.NeqSimDataBase;

public class AddIonScaleSaturationProbe {
  /** The halite brine of `MultiSaltProbe`, at halite saturation. */
  private static final String[] HALITE = {"water", "Na+", "Cl-", "CO3--", "HCO3-"};
  private static final double[] HALITE_MOLES = {1.0, 0.12, 0.12, 0.004, 0.002};
  /** The same brine under saturation, so the dose adds rather than removes. */
  private static final double[] DILUTE_MOLES = {1.0, 0.05, 0.05, 0.004, 0.002};
  /** A MEG-bearing brine, to see whether the Pitzer flash and the class's swap run. */
  private static final String[] MEG_BRINE = {"water", "Na+", "Cl-", "CO3--", "HCO3-", "MEG"};
  private static final double[] MEG_MOLES = {1.0, 0.12, 0.12, 0.004, 0.002, 0.1};
  /** A hydromagnesite topology, if the Pitzer dataset covers it; the class has a branch. */
  private static final String[] HYDROMAGNESITE = {"water", "Mg++", "CO3--", "OH-", "Na+", "Cl-"};
  private static final double[] HYDROMAGNESITE_MOLES = {1.0, 0.01, 0.01, 0.01, 0.02, 0.01};

  public static void main(String[] args) throws Exception {
    columns();
    brine("no_meg", false);
    brine("with_meg", true);
    pitzer("halite_25c", 25.0, 10.0, HALITE, HALITE_MOLES, "NaCl", "Na+", "NaCl");
    pitzer("halite_60c", 60.0, 10.0, HALITE, HALITE_MOLES, "NaCl", "Na+", "NaCl");
    pitzer("halite_90c", 90.0, 10.0, HALITE, HALITE_MOLES, "NaCl", "Na+", "NaCl");
    pitzer("halite_400bara", 25.0, 400.0, HALITE, HALITE_MOLES, "NaCl", "Na+", "NaCl");
    pitzer("halite_chloride", 25.0, 10.0, HALITE, HALITE_MOLES, "NaCl", "Cl-", "NaCl");
    pitzer("dilute_25c", 25.0, 10.0, HALITE, DILUTE_MOLES, "NaCl", "Na+", "NaCl");
    pitzer("unknown_salt", 25.0, 10.0, HALITE, HALITE_MOLES, "NotARealSalt", "Na+", "NaCl");
    pitzer("absent_ion", 25.0, 10.0, HALITE, HALITE_MOLES, "NaCl", "Br-", "NaCl");
    pitzer("absent_target", 25.0, 10.0, HALITE, HALITE_MOLES, "BaSO4", "Na+", "NaCl");
    pitzer("hydromagnesite", 25.0, 10.0, HYDROMAGNESITE, HYDROMAGNESITE_MOLES,
        "hydromagnesite (3MgCO3-Mg(OH)2-3H2O)", "Mg++",
        "hydromagnesite (3MgCO3-Mg(OH)2-3H2O)");
    pitzer("with_meg", 25.0, 10.0, MEG_BRINE, MEG_MOLES, "NaCl", "Na+", "NaCl");
  }

  private static void columns() throws Exception {
    try (NeqSimDataBase database = new NeqSimDataBase();
        ResultSet dataSet = database.getResultSet("SELECT * FROM compsalt")) {
      ResultSetMetaData metadata = dataSet.getMetaData();
      line("compsalt_column_count", metadata.getColumnCount());
      for (int i = 1; i <= metadata.getColumnCount(); i++) {
        line("compsalt_column_" + i, metadata.getColumnName(i));
      }
      if (dataSet.next()) {
        line("compsalt_has_rows", 1);
        for (int i = 1; i <= metadata.getColumnCount(); i++) {
          line("compsalt_first_" + metadata.getColumnName(i), dataSet.getString(i));
        }
      } else {
        line("compsalt_has_rows", 0);
      }
    }
  }

  private static void brine(String tag, boolean withMeg) throws Exception {
    SystemInterface system = new SystemElectrolyteCPAstatoil(298.15, 10.0);
    system.addComponent("methane", 90.0);
    system.addComponent("CO2", 0.1);
    system.addComponent("water", 1.0, "kg/sec");
    system.addComponent("Na+", 4e-5);
    system.addComponent("Cl-", 4e-5);
    system.addComponent("OH-", 220e-5);
    system.addComponent("Fe++", 110.1e-5);
    if (withMeg) {
      system.addComponent("MEG", 0.1);
    }
    system.chemicalReactionInit();
    system.createDatabase(true);
    system.setMixingRule(10);
    system.setMultiPhaseCheck(true);

    ThermodynamicOperations operations = new ThermodynamicOperations(system);
    try {
      operations.TPflash();
    } catch (RuntimeException ex) {
      line(tag + "_flash_exception", describe(ex));
      return;
    }
    int phase = system.getPhaseNumberOfPhase("aqueous");
    line(tag + "_aqueous_phase_number", phase);
    line(tag + "_temperature_K_before", system.getTemperature());
    line(tag + "_pressure_bara_before", system.getPressure());
    line(tag + "_fe_before", moles(system, phase, "Fe++"));
    if (withMeg) {
      line(tag + "_meg_before", moles(system, phase, "MEG"));
      line(tag + "_water_before", moles(system, phase, "water"));
    }

    operations.addIonToScaleSaturation(phase, "FeCO3", "Fe++");
    line(tag + "_temperature_K_after", system.getTemperature());
    line(tag + "_pressure_bara_after", system.getPressure());
    line(tag + "_fe_after", moles(system, phase, "Fe++"));
    if (withMeg) {
      line(tag + "_meg_after", moles(system, phase, "MEG"));
      line(tag + "_water_after", moles(system, phase, "water"));
    }

    reportTable(tag, operations.getResultTable());
  }

  /**
   * One `SystemPitzer` brine, flashed, then dosed. The gammas are printed because the
   * class's ratios are the phase model's: a port that read a different model would give
   * a plausible answer about a different brine.
   */
  private static void pitzer(String tag, double temperatureC, double pressureBara, String[] components,
      double[] moles, String salt, String ion, String ratioSalt) throws Exception {
    SystemInterface system = new SystemPitzer(273.15 + temperatureC, pressureBara);
    for (int i = 0; i < components.length; i++) {
      system.addComponent(components[i], moles[i]);
    }
    system.setMixingRule(2);
    system.setMultiPhaseCheck(true);

    ThermodynamicOperations operations = new ThermodynamicOperations(system);
    try {
      operations.TPflash();
    } catch (Exception ex) {
      line(tag + "_flash_exception", describe(ex));
      return;
    }
    int phase = system.getPhaseNumberOfPhase("aqueous");
    line(tag + "_aqueous_phase_number", phase);
    if (phase < 0) {
      return;
    }
    line(tag + "_temperature_K_before", system.getTemperature());
    line(tag + "_pressure_bara_before", system.getPressure());
    line(tag + "_phase_moles_before", system.getPhase(phase).getNumberOfMolesInPhase());
    line(tag + "_ion_moles_before", moles(system, phase, ion));
    line(tag + "_water_moles_before", moles(system, phase, "water"));
    composition(tag + "_before", system, phase);
    try {
      line(tag + "_target_ratio_before", operations.getRelativeScalePotential(phase, ratioSalt));
    } catch (Exception ex) {
      line(tag + "_target_ratio_before_exception", describe(ex));
    }

    try {
      operations.addIonToScaleSaturation(phase, salt, ion);
    } catch (Exception ex) {
      line(tag + "_dose_exception", describe(ex));
      return;
    }
    int after = system.getPhaseNumberOfPhase("aqueous");
    line(tag + "_aqueous_phase_number_after", after);
    if (after < 0) {
      return;
    }
    line(tag + "_temperature_K_after", system.getTemperature());
    line(tag + "_pressure_bara_after", system.getPressure());
    line(tag + "_phase_moles_after", system.getPhase(after).getNumberOfMolesInPhase());
    line(tag + "_ion_moles_after", moles(system, after, ion));
    line(tag + "_water_moles_after", moles(system, after, "water"));
    composition(tag + "_after", system, after);
    reportTable(tag, operations.getResultTable());
    try {
      line(tag + "_target_ratio_after", operations.getRelativeScalePotential(after, ratioSalt));
    } catch (Exception ex) {
      line(tag + "_target_ratio_after_exception", describe(ex));
    }
  }

  private static void composition(String tag, SystemInterface system, int phase) {
    PhaseInterface fluidPhase = system.getPhase(phase);
    int water = fluidPhase.getComponent("water").getComponentNumber();
    for (int i = 0; i < fluidPhase.getNumberOfComponents(); i++) {
      String name = fluidPhase.getComponent(i).getName();
      line(tag + "_x_" + name, fluidPhase.getComponent(i).getx());
      line(tag + "_gamma_" + name, fluidPhase.getActivityCoefficient(i, water));
    }
  }

  private static void reportTable(String tag, String[][] table) {
    line(tag + "_table_rows", table.length);
    line(tag + "_table_columns", table.length == 0 ? 0 : table[0].length);
    for (int row = 0; row < table.length; row++) {
      for (int column = 0; column < table[row].length; column++) {
        String cell = table[row][column];
        if (cell != null && !cell.isEmpty()) {
          line(tag + "_table_" + row + "_" + column, cell);
        }
      }
    }
  }

  private static String describe(Exception ex) {
    return ex.getClass().getSimpleName() + ": " + String.valueOf(ex.getMessage());
  }

  private static double moles(SystemInterface system, int phase, String component) {
    if (!system.getPhase(phase).hasComponent(component)) {
      return Double.NaN;
    }
    return system.getPhase(phase).getComponent(component).getNumberOfMolesInPhase();
  }

  private static void line(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void line(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }
}

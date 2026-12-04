// `AddIonToScaleSaturation`: the COMPSALT column names, the table it actually returns,
// and the composition and MEG it leaves behind.
//
//     javac -proc:none -cp neqsim-588eeac.jar AddIonScaleSaturationProbe.java
//     java -cp .:neqsim-588eeac.jar AddIonScaleSaturationProbe > captures/add_ion_scale_saturation_probe.tsv
//
// At `588eeac` the Ksp-water columns are found and the no-MEG table is populated. The MEG
// state is refused by the reactive electrolyte-CPA balance guard, so the probe records the
// exception rather than aborting the run.

import java.sql.ResultSet;
import java.sql.ResultSetMetaData;
import java.util.Locale;
import neqsim.thermo.system.SystemElectrolyteCPAstatoil;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.util.database.NeqSimDataBase;

public class AddIonScaleSaturationProbe {
  public static void main(String[] args) throws Exception {
    columns();
    brine("no_meg", false);
    brine("with_meg", true);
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
      line(tag + "_flash_exception", ex.getClass().getSimpleName() + ": " + ex.getMessage());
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

    String[][] table = operations.getResultTable();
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

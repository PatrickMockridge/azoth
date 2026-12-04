import java.awt.GraphicsEnvironment;
import java.util.Locale;
import neqsim.thermo.system.SystemFurstElectrolyteEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermodynamicoperations.OperationInterface;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * Probes PloadingCurve2 at neqsim-588eeac.jar on the fluid its own example builds:
 * whether the constructor can run headless, the 50-column curve and its unwritten first
 * column, the ignored-argument and null getters, and the mutation the curve leaves on the
 * caller's system.
 *
 * <pre>
 * javac -proc:none -cp neqsim-588eeac.jar PloadingCurveProbe.java
 * java -cp .:neqsim-588eeac.jar PloadingCurveProbe &gt; captures/ploading_curve_probe.tsv
 * </pre>
 */
public final class PloadingCurveProbe {
  private static final double TEMPERATURE_K = 273.15 + 75.0;
  private static final double PRESSURE_BARA = 1.3;
  private static final double MDEA_MOLES = 11.21;
  private static final double CO2_LOADING = 0.65;

  private PloadingCurveProbe() {}

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    section("environment");
    txt("java.awt.headless", System.getProperty("java.awt.headless"));
    txt("graphics_environment_is_headless", GraphicsEnvironment.isHeadless());

    SystemFurstElectrolyteEos system = new SystemFurstElectrolyteEos(TEMPERATURE_K, PRESSURE_BARA);
    system.addComponent("CO2", CO2_LOADING * MDEA_MOLES);
    system.addComponent("water", 100.0 - MDEA_MOLES - CO2_LOADING * MDEA_MOLES);
    system.addComponent("MDEA", MDEA_MOLES);
    system.chemicalReactionInit();
    system.createDatabase(true);
    system.setMixingRule(4);
    system.init(0);

    printFeed(system);
    section("hard_coded_indices");
    txt("phase_0.type", system.getPhase(0).getType());
    txt("phase_0.component_0.name", system.getPhase(0).getComponent(0).getName());
    txt("phase_1.type", system.getPhase(1).getType());
    txt("phase_1.component_2.name", system.getPhase(1).getComponent(2).getName());
    kv("phase_1.component_2.moles",
        system.getPhase(1).getComponent(2).getNumberOfMolesInPhase());

    ThermodynamicOperations operations = new ThermodynamicOperations(system);
    section("calcPloadingCurve");
    try {
      operations.calcPloadingCurve();
      txt("calcPloadingCurve.outcome", "returned");
    } catch (Throwable thrown) {
      txt("calcPloadingCurve.error_class", thrown.getClass().getName());
      txt("calcPloadingCurve.error_message", thrown.getMessage());
    }

    OperationInterface operation = operations.getOperation();
    txt("operation.class", operation == null ? "null" : operation.getClass().getName());
    if (operation != null) {
      printPoints(operation);
      double[] array = operation.get("x");
      txt("get.x", array == null ? "null" : "double[" + array.length + "]");
      txt("getResultTable", operation.getResultTable() == null ? "null" : "not null");
      txt("getJFreeChart", operation.getJFreeChart("x") == null ? "null" : "not null");
    }
    printState(system);
    // The constructor's JFrame leaves a non-daemon AWT thread; without this the JVM hangs.
    System.exit(0);
  }

  private static void section(String name) {
    System.out.printf("%n=== %s%n", name);
  }

  private static void kv(String key, double value) {
    System.out.printf(Locale.ROOT, "%-52s %.17g%n", key, value);
  }

  private static void txt(String key, Object value) {
    System.out.printf("%-52s %s%n", key, String.valueOf(value));
  }

  private static void printFeed(SystemInterface system) {
    section("feed");
    txt("number_of_components", system.getNumberOfComponents());
    for (int i = 0; i < system.getNumberOfComponents(); i++) {
      txt("component." + i + ".name", system.getComponent(i).getName());
      kv("component." + i + ".moles", system.getComponent(i).getNumberOfMolesInPhase());
    }
    kv("feed.temperature_K", system.getTemperature());
    kv("feed.pressure_bara", system.getPressure());
    kv("feed.total_moles", system.getTotalNumberOfMoles());
  }

  private static void printState(SystemInterface system) {
    section("system_after_the_curve");
    kv("system.temperature_K", system.getTemperature());
    kv("system.pressure_bara", system.getPressure());
    kv("system.total_moles", system.getTotalNumberOfMoles());
    txt("system.number_of_phases", system.getNumberOfPhases());
    for (int i = 0; i < system.getNumberOfComponents(); i++) {
      txt("component." + i + ".name", system.getComponent(i).getName());
      kv("component." + i + ".moles", system.getComponent(i).getNumberOfMolesInPhase());
    }
  }

  private static void printPoints(OperationInterface operation) {
    double[][] first = operation.getPoints(0);
    double[][] arbitrary = operation.getPoints(99);
    section("points");
    txt("getPoints.0.row_count", first.length);
    txt("getPoints.0.column_count", first.length == 0 ? 0 : first[0].length);
    txt("getPoints.0.identity_equals.getPoints.99", first == arbitrary);
    int nanCount = 0;
    int zeroColumnCount = 0;
    int nullRowCount = 0;
    for (int row = 0; row < first.length; row++) {
      if (first[row] == null) {
        nullRowCount++;
        continue;
      }
      for (int column = 0; column < first[row].length; column++) {
        if (Double.isNaN(first[row][column])) {
          nanCount++;
        }
        if (column == 0 && first[row][column] == 0.0) {
          zeroColumnCount++;
        }
      }
    }
    txt("points.null_row_count", nullRowCount);
    txt("points.nan_count", nanCount);
    txt("points.zero_entries_in_column_0", zeroColumnCount);
    for (int row = 0; row < first.length; row++) {
      if (first[row] == null) {
        System.out.println("points.row." + row + " null");
        continue;
      }
      StringBuilder line = new StringBuilder();
      line.append("points.row.").append(row);
      for (int column = 0; column < first[row].length; column++) {
        line.append(' ').append(String.format(Locale.ROOT, "%.17g", first[row][column]));
      }
      System.out.println(line);
    }
  }
}

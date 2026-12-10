// The asphaltene onset, pinned from a start the fluid is whole at.
//
// The committed `AsphalteneOnsetProbe` measured the family's defect and pinned no onset:
// its 2 mol% asphaltene fluid carries a solid at every pressure from 150 down to 5 bara,
// so `AsphalteneOnsetPressureFlash` refuses the start it is given and the temperature
// scan walks down from a precipitated state. This probe sweeps the inventory to find a
// fluid that is whole at a start, then records the class's answer beside a manual scan
// that builds a fresh system at every trial.
//
// It also prints the databank row's constants, because NeqSim reads the `TC` column as
// Celsius: the row's 776.85 is 1050 K by the time `Component` holds it.
//
//   javac -proc:none -cp neqsim-588eeac.jar AsphalteneOnsetPinProbe.java
//   java -cp .:neqsim-588eeac.jar AsphalteneOnsetPinProbe > captures/asphaltene_onset_pin_probe.tsv

import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.saturationops.AsphalteneOnsetPressureFlash;
import neqsim.thermodynamicoperations.flashops.saturationops.AsphalteneOnsetTemperatureFlash;

public final class AsphalteneOnsetPinProbe {

  private static final String[] NAMES =
      {"methane", "ethane", "propane", "n-butane", "n-heptane", "nC10", "asphaltene"};
  private static final double[] LIGHT = {0.30, 0.05, 0.05, 0.03, 0.05, 0.50};
  private static final double LIGHT_SUM = 0.98;
  private static final double[] LOADINGS = {0.02, 0.005, 0.002, 0.0005, 0.0002};
  private static final double[] TEMPERATURES = {333.15, 373.15, 413.15, 473.15, 543.15};

  private AsphalteneOnsetPinProbe() {}

  public static void main(String[] args) {
    printRowConstants();
    for (double loading : LOADINGS) {
      double[] z = feed(loading);
      System.out.printf("%n# asphaltene %.15g, T = 333.150000000000 K%n", loading);
      for (double pressure : new double[] {150.0, 100.0, 60.0}) {
        System.out.printf("  solid_at[%.12g] = %.15g%n", pressure, solidFraction(z, 333.15, pressure));
      }
      runPressureClass(z, 60.0);
      runFreshScan(z, 333.15, 60.0, 1.0);
      runTemperatureClass(z);
    }
    // The class's 10 bara transition is not a solid: the oil phase there is more than
    // half asphaltene by mass, and `hasPrecipitate` counts an asphaltene-rich liquid.
    // A fresh solid-check flash at those temperatures reports two fluid phases.
    System.out.printf("%n# fresh solid fractions at 10 bara, rich fluid%n");
    double[] rich = feed(0.02);
    for (double temperature = 543.15; temperature >= 493.15; temperature -= 10.0) {
      System.out.printf("  solid_at_T[%.12g] = %.15g%n", temperature,
          solidFraction(rich, temperature, 10.0));
    }
  }

  private static void printRowConstants() {
    SystemInterface fluid = new SystemSrkEos(300.0, 1.0);
    fluid.addComponent("asphaltene", 1.0);
    fluid.init(0);
    ComponentInterface row = fluid.getPhase(0).getComponent(0);
    System.out.printf("row.tc_K = %.15g%n", row.getTC());
    System.out.printf("row.pc_Pa = %.15g%n", row.getPC());
    System.out.printf("row.omega = %.15g%n", row.getAcentricFactor());
    System.out.printf("row.molar_mass = %.15g%n", row.getMolarMass());
    System.out.printf("row.heat_of_fusion = %.15g%n", row.getHeatOfFusion());
    System.out.printf("row.triple_point_K = %.15g%n", row.getTriplePointTemperature());
    System.out.printf("row.normal_liquid_density = %.15g%n", row.getNormalLiquidDensity());
  }

  private static double[] feed(double loading) {
    double[] z = new double[NAMES.length];
    for (int i = 0; i < LIGHT.length; i++) {
      z[i] = LIGHT[i] * (1.0 - loading) / LIGHT_SUM;
    }
    z[LIGHT.length] = loading;
    return z;
  }

  private static SystemInterface fresh(double[] z, double temperature, double pressure) {
    SystemInterface fluid = new SystemSrkEos(temperature, pressure);
    for (int i = 0; i < NAMES.length; i++) {
      fluid.addComponent(NAMES[i], z[i]);
    }
    fluid.setMixingRule(2);
    fluid.setSolidPhaseCheck("asphaltene");
    fluid.init(0);
    fluid.init(1);
    return fluid;
  }

  private static void flash(SystemInterface fluid) {
    new ThermodynamicOperations(fluid).TPflash();
  }

  private static double solidFraction(SystemInterface fluid) {
    double inventory = 0.0;
    double solid = 0.0;
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      PhaseInterface phase = fluid.getPhase(p);
      String type = phase.getPhaseTypeName().toLowerCase();
      for (int c = 0; c < phase.getNumberOfComponents(); c++) {
        if (!phase.getComponent(c).getComponentName().toLowerCase().contains("asphalten")) {
          continue;
        }
        double moles = phase.getComponent(c).getNumberOfMolesInPhase();
        inventory += p == 0 ? phase.getComponent(c).getNumberOfmoles() : 0.0;
        if (type.contains("solid") || type.contains("asphalten")) {
          solid += moles;
        }
      }
    }
    return inventory > 0.0 ? solid / inventory : 0.0;
  }

  private static double solidFraction(double[] z, double temperature, double pressure) {
    SystemInterface fluid = fresh(z, temperature, pressure);
    flash(fluid);
    return solidFraction(fluid);
  }

  private static void printPhases(SystemInterface fluid) {
    StringBuilder line = new StringBuilder("  phases =");
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      line.append(' ').append(fluid.getPhase(p).getType()).append(':')
          .append(String.format("%.12g", fluid.getPhase(p).getBeta()));
    }
    System.out.println(line);
  }

  private static void runPressureClass(double[] z, double start) {
    SystemInterface fluid = fresh(z, 333.15, start);
    try {
      AsphalteneOnsetPressureFlash onset = new AsphalteneOnsetPressureFlash(fluid, start, 1.0);
      onset.run();
      System.out.printf("  class.onset_pressure_bara = %.15g%n", onset.getOnsetPressure());
      System.out.printf("  class.lower_onset_pressure_bara = %.15g%n", onset.getLowerOnsetPressure());
      System.out.printf("  class.onset_found = %.15g%n", onset.isOnsetFound() ? 1.0 : 0.0);
      System.out.printf("  class.precipitated_fraction = %.15g%n", onset.getPrecipitatedFraction());
      if (onset.isOnsetFound()) {
        SystemInterface below = fresh(z, 333.15, Math.max(1.0, onset.getOnsetPressure() - 0.1));
        flash(below);
        printPhases(below);
        System.out.printf("  class.solid_below = %.15g%n", solidFraction(below));
      }
    } catch (RuntimeException error) {
      System.out.printf("  # class search failed: %s: %s%n",
          error.getClass().getSimpleName(), error.getMessage());
    }
  }

  private static void runFreshScan(double[] z, double temperature, double start, double min) {
    try {
      if (solidFraction(z, temperature, start) > 0.0) {
        System.out.println("  # fresh scan: start is precipitated");
        return;
      }
      double previous = start;
      double pressure = start;
      while (pressure > min) {
        double current = Math.max(min, pressure - 5.0);
        if (current == pressure) {
          break;
        }
        if (solidFraction(z, temperature, current) > 0.0) {
          double upper = previous;
          double lower = current;
          while (upper - lower > 0.1) {
            double middle = 0.5 * (upper + lower);
            if (solidFraction(z, temperature, middle) > 0.0) {
              lower = middle;
            } else {
              upper = middle;
            }
          }
          System.out.printf("  fresh.onset_pressure_bara = %.15g%n", 0.5 * (upper + lower));
          return;
        }
        previous = current;
        pressure = current;
      }
      System.out.println("  fresh.onset_pressure_bara = NaN");
    } catch (RuntimeException error) {
      System.out.printf("  # fresh scan failed: %s: %s%n",
          error.getClass().getSimpleName(), error.getMessage());
    }
  }

  private static void runTemperatureClass(double[] z) {
    for (double pressure : new double[] {60.0, 10.0}) {
      for (boolean decreasing : new boolean[] {true, false}) {
        for (double start : new double[] {333.15, 543.15}) {
          if (decreasing && start < 333.15) {
            continue;
          }
          if (!decreasing && start > 543.15) {
            continue;
          }
          SystemInterface fluid = fresh(z, start, pressure);
          try {
            AsphalteneOnsetTemperatureFlash onset =
                new AsphalteneOnsetTemperatureFlash(fluid, start, 273.15, 543.15);
            onset.setSearchDecreasing(decreasing);
            onset.run();
            System.out.printf(
                "  class.onset_temperature[P=%.12g,dir=%.12g,start=%.12g] = %.15g%n",
                pressure, decreasing ? 1.0 : 0.0, start, onset.getOnsetTemperature());
          } catch (RuntimeException error) {
            System.out.printf("  # temperature search failed: %s: %s%n",
                error.getClass().getSimpleName(), error.getMessage());
          }
        }
      }
    }
  }
}

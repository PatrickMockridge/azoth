// The PH flash with a solid check, driven through the example NeqSim ships:
// `VLSolidTPFLash` builds a PR gas, sets CO2 as the one solid-checked component, flashes it,
// then asks PHsolidFlash for the temperature at an enthalpy 1000 J lower.
//
// The probe also runs the same composition scaled to one mole and prints the molar Hspec,
// so the port can be written on a molar feed without changing the path.
//
// A capture, not a test: run it against the pinned jar and commit what it prints.
//   javac -proc:none -cp neqsim-588eeac.jar PHsolidFlashProbe.java
//   java -cp .:neqsim-588eeac.jar PHsolidFlashProbe > captures/ph_solid_flash_probe.tsv

import java.lang.reflect.Method;
import neqsim.thermo.ThermodynamicModelSettings;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.component.ComponentSolid;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class PHsolidFlashProbe {

  private static final String[] NAMES = {
    "nitrogen", "CO2", "methane", "ethane", "propane", "i-butane", "n-butane",
    "i-pentane", "n-pentane", "n-hexane", "n-heptane"
  };

  private static final double[] MOLES = {
    0.379, 100.0, 85.299, 7.359, 3.1, 0.504, 0.85, 0.323, 0.231, 0.173, 0.078
  };

  private static void row(String key, double value) {
    System.out.printf("%s = %.15g%n", key, value);
  }

  public static void main(String[] args) {
    run("vl_solid_tp_flash_example", MOLES, 208.2, 18.34, -1000.0);
    double total = 0.0;
    for (double value : MOLES) {
      total += value;
    }
    double[] scaled = new double[MOLES.length];
    for (int i = 0; i < MOLES.length; i++) {
      scaled[i] = MOLES[i] / total;
    }
    run("same_feed_one_mole", scaled, 208.2, 18.34, -1000.0 / total);
  }

  private static void run(
      String label, double[] moles, double initialTemperature, double pressureBara, double deltaH) {
    System.out.printf(
        "# %s: PR feed at T_initial = %.15g K, P = %.15g bara, dH = %.15g J%n",
        label, initialTemperature, pressureBara, deltaH);
    try {
      SystemInterface system = new SystemPrEos(initialTemperature, pressureBara);
      for (int i = 0; i < NAMES.length; i++) {
        system.addComponent(NAMES[i], moles[i]);
      }
      system.createDatabase(true);
      system.setMixingRule(2);
      system.init(0);
      system.setSolidPhaseCheck("CO2");
      ThermodynamicOperations operations = new ThermodynamicOperations(system);

      boolean warmBefore = warmStart();
      operations.TPflash();
      system.init(3);
      double totalMoles = system.getTotalNumberOfMoles();
      double enthalpyBefore = system.getEnthalpy();
      double hspec = enthalpyBefore + deltaH;

      row("total_moles", totalMoles);
      row("initial_temperature_K", initialTemperature);
      row("pressure_bara", pressureBara);
      row("enthalpy_before_J", enthalpyBefore);
      row("enthalpy_before_molar_J_per_mol", enthalpyBefore / totalMoles);
      row("Hspec_J", hspec);
      row("Hspec_molar_J_per_mol", hspec / totalMoles);
      row("warm_start_before", warmBefore ? 1.0 : 0.0);

      operations.PHsolidFlash(hspec);
      row("warm_start_after", warmStart() ? 1.0 : 0.0);

      reportState("after", system, hspec);
      // VLSolidTPFLash calls testSystem.init(3) after the operation; record whether that
      // changes the state the operation left behind.
      system.init(3);
      reportState("after_init3", system, hspec);
    } catch (Throwable error) {
      System.out.printf(
          "# failed: %s: %s%n", error.getClass().getSimpleName(), error.getMessage());
    }
    System.out.println();
  }

  private static void reportState(String prefix, SystemInterface system, double hspec) {
    row(prefix + ".temperature_K", system.getTemperature());
    row(prefix + ".phases", system.getNumberOfPhases());
    row(prefix + ".enthalpy_J", system.getEnthalpy());
    row(prefix + ".enthalpy_residual_J", hspec - system.getEnthalpy());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      System.out.printf("%s.phase[%d].type = %s%n", prefix, p, phase.getType());
      row(prefix + ".phase[" + p + "].beta", phase.getBeta());
      row(prefix + ".phase[" + p + "].temperature_K", phase.getTemperature());
      row(prefix + ".phase[" + p + "].enthalpy_J", phase.getEnthalpy());
      row(prefix + ".phase[" + p + "].moles", phase.getNumberOfMolesInPhase());
      row(prefix + ".phase[" + p + "].z_factor", phase.getZ());
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface component = phase.getComponent(i);
        row(
            prefix + ".phase[" + p + "].x[" + component.getComponentName() + "]",
            component.getx());
        if (component instanceof ComponentSolid solid) {
          row(
              prefix + ".phase[" + p + "].solid_fugacity_coefficient["
                  + component.getComponentName() + "]",
              solid.getFugacityCoefficient());
          row(
              prefix + ".phase[" + p + "].solid_log_fugacity_coefficient["
                  + component.getComponentName() + "]",
              solid.getLogFugacityCoefficient());
        }
      }
    }
  }

  private static boolean warmStart() {
    try {
      Method method = ThermodynamicModelSettings.class.getDeclaredMethod("isUseWarmStartKValues");
      method.setAccessible(true);
      return (Boolean) method.invoke(null);
    } catch (Throwable error) {
      throw new IllegalStateException("Unable to read the warm-start flag", error);
    }
  }
}

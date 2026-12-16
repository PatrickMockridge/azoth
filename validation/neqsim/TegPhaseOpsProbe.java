// NeqSim's glycol phase-state operations at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegPhaseOpsProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegPhaseOpsProbe \
//       > captures/teg_phase_ops_probe.tsv
//
// `SimpleTEGAbsorber` edits phase inventories, then calls initBeta, init_x_y and init(2),
// and extracts logical phases with phaseToSystem. This probe records those calls on a
// flashed Statoil-CPA TEG/water/hydrocarbon state before and after each step.

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class TegPhaseOpsProbe {
  private interface Call {
    double evaluate() throws Exception;
  }

  private static void number(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key, error.getClass().getName(),
          String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value == null ? "" : value.replace('\n', ' '));
  }

  private static void bool(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void dumpPhase(String prefix, SystemInterface system, int p) {
    PhaseInterface phase = system.getPhase(p);
    String base = prefix + ".phase." + p;
    text(base + ".class", phase.getClass().getName());
    text(base + ".type", phase.getPhaseTypeName());
    number(base + ".beta", phase::getBeta);
    number(base + ".moles", phase::getNumberOfMolesInPhase);
    number(base + ".temperature", phase::getTemperature);
    number(base + ".pressure", phase::getPressure);
    number(base + ".density", phase::getDensity);
    number(base + ".molar_mass", phase::getMolarMass);
    number(base + ".enthalpy_J", phase::getEnthalpy);
    number(base + ".entropy_J_per_K", phase::getEntropy);
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface component = phase.getComponent(i);
      String cp = base + ".component." + i;
      text(cp + ".name", component.getName());
      number(cp + ".x", component::getx);
      number(cp + ".moles_in_phase", component::getNumberOfMolesInPhase);
      number(cp + ".moles_total", component::getNumberOfmoles);
      number(cp + ".fugacity_coefficient", component::getFugacityCoefficient);
    }
  }

  private static void dumpSystem(String prefix, SystemInterface system) {
    number(prefix + ".phase_count", system::getNumberOfPhases);
    number(prefix + ".total_moles", system::getTotalNumberOfMoles);
    number(prefix + ".temperature", system::getTemperature);
    number(prefix + ".pressure", system::getPressure);
    number(prefix + ".enthalpy_J", system::getEnthalpy);
    bool(prefix + ".multiphase_check", system.doMultiPhaseCheck());
    text(prefix + ".mixing_rule", system.getMixingRuleName());
    text(prefix + ".class", system.getClass().getName());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      dumpPhase(prefix, system, p);
    }
  }

  private static SystemInterface twoPhaseFluid() {
    SystemSrkCPAstatoil fluid = new SystemSrkCPAstatoil(303.15, 70.0);
    fluid.addComponent("methane", 0.80);
    fluid.addComponent("ethane", 0.03);
    fluid.addComponent("propane", 0.02);
    fluid.addComponent("CO2", 0.02);
    fluid.addComponent("nitrogen", 0.01);
    fluid.addComponent("water", 0.005);
    fluid.addComponent("TEG", 0.115);
    fluid.setMixingRule(10);
    fluid.setMultiPhaseCheck(true);
    ThermodynamicOperations operations = new ThermodynamicOperations(fluid);
    operations.TPflash();
    fluid.init(2);
    return fluid;
  }

  private static void dumpTransfer(String prefix, SystemInterface system) {
    double delta = 1.0e-5;
    number(prefix + ".water_before_gas_moles", () -> {
      return system.getPhase(0).getComponent("water").getNumberOfMolesInPhase();
    });
    number(prefix + ".water_before_solvent_moles", () -> {
      return system.getPhase(1).getComponent("water").getNumberOfMolesInPhase();
    });
    try {
      system.addComponent("water", -delta, 0);
      system.addComponent("water", delta, 1);
      number(prefix + ".water_after_transfer_gas_moles", () -> {
        return system.getPhase(0).getComponent("water").getNumberOfMolesInPhase();
      });
      number(prefix + ".water_after_transfer_solvent_moles", () -> {
        return system.getPhase(1).getComponent("water").getNumberOfMolesInPhase();
      });
      dumpSystem(prefix + ".after_transfer", system);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.after_transfer\tREFUSED\t%s: %s%n", prefix,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    try {
      system.initBeta();
      dumpSystem(prefix + ".after_init_beta", system);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.after_init_beta\tREFUSED\t%s: %s%n", prefix,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    try {
      system.init_x_y();
      dumpSystem(prefix + ".after_init_x_y", system);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.after_init_x_y\tREFUSED\t%s: %s%n", prefix,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    try {
      system.init(2);
      dumpSystem(prefix + ".after_init_2", system);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.after_init_2\tREFUSED\t%s: %s%n", prefix,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }

  public static void main(String[] args) {
    SystemInterface base;
    try {
      base = twoPhaseFluid();
      dumpSystem("base.tpflash", base);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "base.tpflash\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
      return;
    }

    for (int mode : new int[] {0, 2, 3}) {
      try {
        SystemInterface copy = base.clone();
        copy.init(mode);
        dumpSystem("init_" + mode, copy);
      } catch (Throwable error) {
        System.out.printf(Locale.ROOT, "init_%d\tREFUSED\t%s: %s%n", mode,
            error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
      }
    }

    try {
      SystemInterface copy = base.clone();
      copy.initBeta();
      dumpSystem("init_beta_only", copy);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "init_beta_only\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    try {
      SystemInterface copy = base.clone();
      copy.init_x_y();
      dumpSystem("init_x_y_only", copy);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "init_x_y_only\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }

    try {
      dumpTransfer("transfer", base.clone());
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "transfer\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }

    try {
      SystemInterface source = base.clone();
      SystemInterface extracted = source.clone();
      extracted.phaseToSystem(extracted.getPhase(0));
      dumpSystem("extract_phase_0", extracted);
      number("extract_phase_0.original_phase0_moles", () -> {
        return source.getPhase(0).getNumberOfMolesInPhase();
      });
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "extract_phase_0\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }

    try {
      SystemInterface source = base.clone();
      SystemInterface extracted = source.clone();
      extracted.phaseToSystem(extracted.getPhase(1));
      dumpSystem("extract_phase_1", extracted);
      number("extract_phase_1.original_phase1_moles", () -> {
        return source.getPhase(1).getNumberOfMolesInPhase();
      });
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "extract_phase_1\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }
}

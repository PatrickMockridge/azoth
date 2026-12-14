// `SimpleAbsorber`'s fixed-point loading controller at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SimpleAbsorberFixedPointProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SimpleAbsorberFixedPointProbe > captures/simple_absorber_fixed_point_probe.tsv
//
// The probe records the upstream test's 353.15 K / 50 bara methane-CO2 feed, the solvent
// inventory the constructor adds, the outlet states before and after `run`, the controller's
// diagnostics, and the phase chemistry left behind. Each case uses its own constructed fluid.

import java.util.Locale;
import java.util.Map;
import neqsim.chemicalreactions.ChemicalReactionOperations;
import neqsim.process.equipment.absorber.SimpleAbsorber;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.equipment.stream.StreamInterface;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemFurstElectrolyteEos;
import neqsim.thermo.system.SystemInterface;

public class SimpleAbsorberFixedPointProbe {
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
    number(base + ".ph_activity", () -> phase.getpH("activity"));
    int count = phase.getNumberOfComponents();
    for (int i = 0; i < count; i++) {
      ComponentInterface component = phase.getComponent(i);
      String cp = base + ".component." + i;
      text(cp + ".name", component.getName());
      number(cp + ".x", component::getx);
      number(cp + ".moles_in_phase", component::getNumberOfMolesInPhase);
      number(cp + ".moles_total", component::getNumberOfmoles);
      number(cp + ".ionic_charge", component::getIonicCharge);
    }
  }

  private static void dumpSystem(String prefix, SystemInterface system) {
    number(prefix + ".phase_count", system::getNumberOfPhases);
    number(prefix + ".total_moles", system::getTotalNumberOfMoles);
    number(prefix + ".temperature", system::getTemperature);
    number(prefix + ".pressure", system::getPressure);
    bool(prefix + ".chemical_system", system.isChemicalSystem());
    text(prefix + ".mixing_rule", system.getMixingRuleName());
    text(prefix + ".class", system.getClass().getName());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      dumpPhase(prefix, system, p);
    }
    try {
      ChemicalReactionOperations ops = system.getChemicalReactionOperations();
      if (ops != null) {
        Map<String, Double> residuals = ops.getReactionLogResiduals();
        for (Map.Entry<String, Double> entry : residuals.entrySet()) {
          System.out.printf(Locale.ROOT, "%s.reaction_residual.%s\t%.17g%n", prefix,
              entry.getKey(), entry.getValue());
        }
        number(prefix + ".max_reaction_log_residual",
            ops::getMaximumAbsoluteReactionLogResidual);
        number(prefix + ".reactive_phase_charge_moles",
            ops::getReactivePhaseChargeMoles);
        number(prefix + ".max_element_balance_residual",
            ops::getMaximumAbsoluteElementBalanceResidual);
      }
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.reaction_state\tREFUSED\t%s: %s%n", prefix,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }

  private static void dumpRawPhaseOne(String prefix, SystemInterface system) {
    try {
      PhaseInterface phase = system.getPhase(1);
      text(prefix + ".raw_phase1.type", phase.getPhaseTypeName());
      number(prefix + ".raw_phase1.beta", phase::getBeta);
      number(prefix + ".raw_phase1.moles", phase::getNumberOfMolesInPhase);
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface component = phase.getComponent(i);
        String cp = prefix + ".raw_phase1.component." + i;
        text(cp + ".name", component.getName());
        number(cp + ".x", component::getx);
        number(cp + ".moles_in_phase", component::getNumberOfMolesInPhase);
      }
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.raw_phase1\tREFUSED\t%s: %s%n", prefix,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
  }

  private static void diagnostics(String prefix, SimpleAbsorber absorber) {
    bool(prefix + ".converged", absorber.isLastRunConverged());
    number(prefix + ".iterations", absorber::getLastIterationCount);
    number(prefix + ".residual", absorber::getLastConvergenceError);
    text(prefix + ".exit_reason", absorber.getLastRunExitReason());
  }

  private static SystemFurstElectrolyteEos feed() {
    SystemFurstElectrolyteEos system = new SystemFurstElectrolyteEos(273.15 + 80.0, 50.0);
    system.addComponent("methane", 120.0);
    system.addComponent("CO2", 20.0);
    system.createDatabase(true);
    system.setMixingRule(4);
    return system;
  }

  private static void runCase(String id, double target) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    SystemFurstElectrolyteEos feedSystem = feed();
    Stream feed = new Stream("feed", feedSystem);
    dumpSystem(id + ".feed_before_constructor", feedSystem);

    SimpleAbsorber absorber;
    try {
      absorber = new SimpleAbsorber("absorber", feed);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.construct\tREFUSED\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
      return;
    }
    absorber.setAproachToEquilibrium(target);
    try {
      java.lang.reflect.Field field = SimpleAbsorber.class.getDeclaredField("absorptionEfficiency");
      field.setAccessible(true);
      number(id + ".target", () -> (double) field.get(absorber));
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.target\tREFUSED\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    number(id + ".constructed.outlet0_moles",
        () -> absorber.getOutletStream(0).getThermoSystem().getTotalNumberOfMoles());
    number(id + ".constructed.outlet1_moles",
        () -> absorber.getOutletStream(1).getThermoSystem().getTotalNumberOfMoles());
    number(id + ".constructed.in0_moles",
        () -> absorber.getInStream(0).getThermoSystem().getTotalNumberOfMoles());
    number(id + ".constructed.in1_moles",
        () -> absorber.getInStream(1).getThermoSystem().getTotalNumberOfMoles());
    text(id + ".constructed.outlet0_name", absorber.getOutletStream(0).getName());
    text(id + ".constructed.outlet1_name", absorber.getOutletStream(1).getName());
    dumpSystem(id + ".constructed.outlet0", absorber.getOutletStream(0).getThermoSystem());
    dumpSystem(id + ".constructed.outlet1", absorber.getOutletStream(1).getThermoSystem());
    diagnostics(id + ".constructed", absorber);

    try {
      absorber.run();
      diagnostics(id + ".after_run", absorber);
      number(id + ".after_run.outlet0_moles",
          () -> absorber.getOutletStream(0).getThermoSystem().getTotalNumberOfMoles());
      number(id + ".after_run.outlet1_moles",
          () -> absorber.getOutletStream(1).getThermoSystem().getTotalNumberOfMoles());
      dumpSystem(id + ".after_run.outlet0", absorber.getOutletStream(0).getThermoSystem());
      dumpSystem(id + ".after_run.outlet1", absorber.getOutletStream(1).getThermoSystem());
      dumpRawPhaseOne(id + ".after_run.outlet0", absorber.getOutletStream(0).getThermoSystem());
      dumpRawPhaseOne(id + ".after_run.outlet1", absorber.getOutletStream(1).getThermoSystem());
      try {
        SystemInterface out1 = absorber.getOutletStream(1).getThermoSystem();
        number(id + ".after_run.loading",
            () -> (out1.getPhase(1).getComponent("CO2").getNumberOfMolesInPhase()
                + out1.getPhase(1).getComponent("HCO3-").getNumberOfMolesInPhase())
                / (out1.getPhase(1).getComponent("MDEA").getNumberOfMolesInPhase()
                    + out1.getPhase(1).getComponent("MDEA+").getNumberOfMolesInPhase()));
      } catch (Throwable error) {
        System.out.printf(Locale.ROOT, "%s.after_run.loading\tREFUSED\t%s: %s%n", id,
            error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
      }
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "%s.run\tREFUSED\t%s: %s%n", id,
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    System.out.println();
  }

  public static void main(String[] args) {
    // The disabled upstream test's feed and target, and the class's default target.
    try {
      SimpleAbsorber fresh = new SimpleAbsorber("diagnostic absorber");
      diagnostics("default_absorber", fresh);
    } catch (Throwable error) {
      System.out.printf(Locale.ROOT, "default_absorber.construct\tREFUSED\t%s: %s%n",
          error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
    }
    runCase("feed_methane120_co2_20_target_0.75", 0.75);
    runCase("feed_methane120_co2_20_target_0.50", 0.50);
    runCase("feed_methane120_co2_20_target_0.00", 0.00);
  }
}

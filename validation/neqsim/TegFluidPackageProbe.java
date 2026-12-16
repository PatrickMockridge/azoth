// Classic SRK and Statoil CPA on the same TEG/water/hydrocarbon state at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegFluidPackageProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegFluidPackageProbe \
//       > captures/teg_fluid_package_probe.tsv
//
// The two NeqSim templates build classic SRK streams; the SimpleTEGAbsorber tests build
// SystemSrkCPAstatoil with mixing rule 10. This capture keeps the two packages separate.

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class TegFluidPackageProbe {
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
      number(cp + ".fugacity_coefficient", component::getFugacityCoefficient);
    }
  }

  private static void dumpSystem(String prefix, SystemInterface system) {
    number(prefix + ".phase_count", system::getNumberOfPhases);
    number(prefix + ".total_moles", system::getTotalNumberOfMoles);
    number(prefix + ".temperature", system::getTemperature);
    number(prefix + ".pressure", system::getPressure);
    number(prefix + ".enthalpy_J", system::getEnthalpy);
    text(prefix + ".mixing_rule", system.getMixingRuleName());
    text(prefix + ".class", system.getClass().getName());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      dumpPhase(prefix, system, p);
    }
  }

  private static SystemInterface build(String kind) {
    SystemInterface fluid;
    if (kind.equals("classic_srk")) {
      fluid = new SystemSrkEos(303.15, 70.0);
    } else {
      fluid = new SystemSrkCPAstatoil(303.15, 70.0);
    }
    fluid.addComponent("methane", 0.80);
    fluid.addComponent("ethane", 0.03);
    fluid.addComponent("propane", 0.02);
    fluid.addComponent("CO2", 0.02);
    fluid.addComponent("nitrogen", 0.01);
    fluid.addComponent("water", 0.005);
    fluid.addComponent("TEG", 0.115);
    if (kind.equals("classic_srk")) {
      fluid.setMixingRule("classic");
    } else {
      fluid.setMixingRule(10);
    }
    fluid.setMultiPhaseCheck(true);
    return fluid;
  }

  public static void main(String[] args) {
    for (String kind : new String[] {"classic_srk", "statoil_cpa"}) {
      System.out.printf(Locale.ROOT, "# %s%n", kind);
      try {
        SystemInterface fluid = build(kind);
        dumpSystem(kind + ".before_flash", fluid);
        ThermodynamicOperations operations = new ThermodynamicOperations(fluid);
        operations.TPflash();
        fluid.init(2);
        dumpSystem(kind + ".after_tpflash", fluid);
      } catch (Throwable error) {
        System.out.printf(Locale.ROOT, "%s.tpflash\tREFUSED\t%s: %s%n", kind,
            error.getClass().getName(), String.valueOf(error.getMessage()).replace('\n', ' '));
      }
      System.out.println();
    }
  }
}

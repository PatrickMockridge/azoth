// NeqSim at pin 588eeac on the combined rich-solvent + hydrocarbon recombination state.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegCombinedFlashProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegCombinedFlashProbe

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.TPmultiflash;

public class TegCombinedFlashProbe {
  static final String[] NAMES = {"nitrogen", "CO2", "methane", "ethane", "propane", "i-butane",
      "n-butane", "i-pentane", "n-pentane", "n-hexane", "n-heptane", "n-octane", "water", "TEG"};
  static final double[] Z = {0.0007405751925846485, 0.009350633262196345, 0.20065119577972992,
      0.07799809633411406, 0.10511196179591256, 0.02982317549912288, 0.06332601168761351,
      0.032490541945838385, 0.03947612993286907, 0.13199561908893745, 0.09146198093274412,
      0.054533979910658524, 0.02589981731225535, 0.1371402813254232};
  static final double T = 297.13513642361977;
  static final double P = 59.82;

  static SystemInterface build() {
    SystemInterface fluid = new SystemSrkCPAstatoil(T, P);
    for (int i = 0; i < NAMES.length; i++) {
      fluid.addComponent(NAMES[i], Z[i]);
    }
    fluid.setMixingRule(10);
    return fluid;
  }

  static void print(String prefix, SystemInterface fluid) {
    System.out.printf(Locale.ROOT, "%s.phase_count\t%d%n", prefix, fluid.getNumberOfPhases());
    System.out.printf(Locale.ROOT, "%s.total_moles\t%.17g%n", prefix,
        fluid.getTotalNumberOfMoles());
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      PhaseInterface phase = fluid.getPhase(p);
      System.out.printf(Locale.ROOT, "%s.phase.%d.type\t%s%n", prefix, p, phase.getPhaseTypeName());
      System.out.printf(Locale.ROOT, "%s.phase.%d.beta\t%.17g%n", prefix, p, phase.getBeta());
      System.out.printf(Locale.ROOT, "%s.phase.%d.moles\t%.17g%n", prefix, p,
          phase.getNumberOfMolesInPhase());
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface component = phase.getComponent(i);
        System.out.printf(Locale.ROOT, "%s.phase.%d.component.%d.name\t%s%n", prefix, p, i,
            component.getName());
        System.out.printf(Locale.ROOT, "%s.phase.%d.component.%d.x\t%.17g%n", prefix, p, i,
            component.getx());
      }
    }
    for (int i = 0; i < NAMES.length; i++) {
      double total = 0.0;
      for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
        total += fluid.getPhase(p).getComponent(i).getNumberOfMolesInPhase();
      }
      System.out.printf(Locale.ROOT, "%s.balance.%d.expected\t%.17g%n", prefix, i,
          Z[i] * fluid.getTotalNumberOfMoles());
      System.out.printf(Locale.ROOT, "%s.balance.%d.actual\t%.17g%n", prefix, i, total);
    }
  }

  public static void main(String[] args) {
    SystemInterface tpflash = build();
    tpflash.setMultiPhaseCheck(true);
    new ThermodynamicOperations(tpflash).TPflash();
    print("tpflash", tpflash);

    SystemInterface multiflash = build();
    new ThermodynamicOperations(multiflash).TPflash();
    print("two_phase_seed", multiflash);
    multiflash.setMultiPhaseCheck(true);
    new TPmultiflash(multiflash, false).run();
    print("direct_tpmultiflash", multiflash);
  }
}

// `eos.aqueous_viscosity`: the viscosity mixing rule's `Gij` and temperature decay.
//
// Prints `PhysicalPropertyMixingRule`'s `Gij` (2-argument `getViscosityGij`) and the
// temperature-dependent `getViscosityGij(i, j, T)` at the 298.15 K reference and at several
// other temperatures for the pairs `INTER.csv` carries a non-zero `GIJVISC` or `GIJVISCT`
// on, in both component orders. The 3-argument value is `Gij` when the pair has no decay,
// and `Gij * exp(-GijDecay * (T - 298.15))` otherwise.
//
//     javac -proc:none -cp neqsim-d9957c3.jar ViscosityMixingProbe.java
//     java -cp .:neqsim-d9957c3.jar ViscosityMixingProbe
//       > captures/viscosity_mixing_probe.tsv

import java.util.Locale;
import neqsim.physicalproperties.mixingrule.PhysicalPropertyMixingRuleInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class ViscosityMixingProbe {

  private ViscosityMixingProbe() {}

  private static final double[] TEMPERATURES = {250.0, 298.15, 300.0, 350.0, 400.0};

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-42s %.17g%n", label, value);
  }

  private static void pair(String label, String first, String second) {
    SystemInterface fluid = new SystemPrEos(300.0, 5.0);
    fluid.addComponent(first, 0.5);
    fluid.addComponent(second, 0.5);
    fluid.setMixingRule(2);
    fluid.setTotalFlowRate(1.0, "mol/sec");
    fluid.init(0);
    new ThermodynamicOperations(fluid).TPflash();
    fluid.initProperties();
    PhaseInterface phase = fluid.getPhase(0);
    PhysicalPropertyMixingRuleInterface rule = phase.getPhysicalProperties().getMixingRule();

    System.out.println("=== " + label);
    System.out.printf(Locale.ROOT, "%-42s %s%n", "n", phase.getNumberOfComponents());
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      System.out.printf(Locale.ROOT, "%-42s %s%n", "name_" + i,
          phase.getComponent(i).getComponentName());
    }
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      for (int j = 0; j < phase.getNumberOfComponents(); j++) {
        row("gij_" + i + "_" + j, rule.getViscosityGij(i, j));
        for (double t : TEMPERATURES) {
          row("gij_at_" + t + "_" + i + "_" + j, rule.getViscosityGij(i, j, t));
        }
      }
    }
    System.out.println();
  }

  public static void main(String[] args) {
    pair("water_methanol", "water", "methanol");
    pair("methanol_water", "methanol", "water");
    pair("water_MEG", "water", "MEG");
    pair("MEG_water", "MEG", "water");
    pair("water_TEG", "water", "TEG");
    pair("TEG_water", "TEG", "water");
  }
}

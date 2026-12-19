import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermo.system.SystemUMRPRUMCEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.TPmultiflash;

/**
 * Bare TPmultiflash on a bubble-point separator liquid: a trivial two-oil split at beta = 0.5,
 * where TPflash returns one phase.
 */
public final class FlashEndpointProbe {
  private FlashEndpointProbe() {}

  private static final String[] NAMES = {"nitrogen", "CO2", "methane", "ethane", "propane",
      "n-butane", "n-pentane", "n-heptane", "nC10", "water", "mercury"};
  private static final double[] Z = {0.0010813130808344801, 0.010761368252726326,
      0.19149429244272534, 0.06491871675801977, 0.07198754395354022, 0.06808751493805126,
      0.05321539395912294, 0.24697888154101316, 0.2844890467518643, 0.006985682806064915,
      2.4551603749640023e-7};

  private static SystemInterface umr() {
    SystemInterface fluid = new SystemUMRPRUMCEos(333.15, 60.0);
    for (int i = 0; i < NAMES.length; i++) {
      fluid.addComponent(NAMES[i], Z[i]);
    }
    fluid.setMixingRule("HV", "UNIFAC_UMRPRU");
    fluid.setMultiPhaseCheck(true);
    fluid.init(0);
    return fluid;
  }

  private static SystemInterface srk() {
    SystemInterface fluid = new SystemSrkEos(333.15, 60.0);
    for (int i = 0; i < NAMES.length; i++) {
      fluid.addComponent(NAMES[i], Z[i]);
    }
    fluid.setMixingRule("classic");
    fluid.setMultiPhaseCheck(true);
    fluid.init(0);
    return fluid;
  }

  private static void print(String label, SystemInterface system) {
    system.init(1);
    System.out.printf(Locale.ROOT, "%s phases=%d%n", label, system.getNumberOfPhases());
    double worst = 0.0;
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      System.out.printf(Locale.ROOT, "  %d type=%s beta=%.17g waterX=%.17g%n", p,
          phase.getPhaseTypeName(), phase.getBeta(), phase.getComponent("water").getx());
      if (p > 0) {
        for (int i = 0; i < phase.getNumberOfComponents(); i++) {
          worst = Math.max(worst, Math.abs(phase.getComponent(i).getx()
              - system.getPhase(0).getComponent(i).getx()));
        }
      }
    }
    System.out.printf(Locale.ROOT, "  max |x(phase p) - x(phase 0)|=%.17g%n", worst);
  }

  private static void run(String tag, SystemInterface seed) {
    SystemInterface tpflash = seed.clone();
    new ThermodynamicOperations(tpflash).TPflash();
    print(tag + " TPflash", tpflash);

    SystemInterface multiflash = seed.clone();
    multiflash.init(1);
    System.out.printf(Locale.ROOT, "%s before TPmultiflash(fresh): phases=%d%n", tag,
        multiflash.getNumberOfPhases());
    new TPmultiflash(multiflash, false).run();
    print(tag + " TPmultiflash(fresh)", multiflash);

    SystemInterface warmed = seed.clone();
    warmed.setMultiPhaseCheck(false);
    new ThermodynamicOperations(warmed).TPflash();
    warmed.setMultiPhaseCheck(true);
    new TPmultiflash(warmed, false).run();
    print(tag + " TPmultiflash(after ordinary TPflash)", warmed);

    if ("umr".equals(tag)) {
      double oil = tpflash.getPhase(0).getComponent("water").getx()
          * tpflash.getPhase(0).getComponent("water").getFugacityCoefficient()
          * tpflash.getPressure("bara");
      SystemInterface pure = new SystemUMRPRUMCEos(333.15, 60.0);
      pure.addComponent("water", 1.0);
      new ThermodynamicOperations(pure).TPflash();
      pure.init(1);
      double reference = pure.getPhase(0).getComponent("water").getx()
          * pure.getPhase(0).getComponent("water").getFugacityCoefficient()
          * pure.getPressure("bara");
      System.out.printf(Locale.ROOT,
          "water fugacity in the single oil=%.17g bara, pure liquid water=%.17g bara, "
              + "ratio=%.17g%n", oil, reference, oil / reference);
    }
  }

  public static void main(String[] args) {
    run("umr", umr());
    run("srk", srk());
  }
}

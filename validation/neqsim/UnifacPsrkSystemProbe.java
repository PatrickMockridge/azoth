// `SystemUNIFACpsrk`'s TP flash, as NeqSim runs it.
//
// `FlashTp` already flashes this system for its activity coefficients; this probe prints the
// phase split the port's `eos.ge_flash` with `liquid_model = "unifac_psrk"` must reproduce.
//
//   javac -proc:none -cp neqsim-588eeac.jar UnifacPsrkSystemProbe.java
//   java -cp .:neqsim-588eeac.jar UnifacPsrkSystemProbe > captures/unifac_psrk_system_probe.tsv

import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemUNIFACpsrk;

public class UnifacPsrkSystemProbe {

  private static void vector(String key, double[] values) {
    StringBuilder line = new StringBuilder();
    for (int i = 0; i < values.length; i++) {
      if (i > 0) {
        line.append(", ");
      }
      line.append(String.format("%.17g", values[i]));
    }
    System.out.printf("%s = [%s]%n", key, line);
  }

  public static void main(String[] args) {
    SystemInterface fluid = new SystemUNIFACpsrk(298.15, 1.0);
    fluid.addComponent("methanol", 0.5);
    fluid.addComponent("water", 0.5);
    fluid.createDatabase(true);
    fluid.setMixingRule("classic");
    new ThermodynamicOperations(fluid).TPflash();
    fluid.initProperties();

    System.out.println("=== unifac_psrk_methanol_water_298_15_k_1_bar");
    System.out.printf("phases = %d%n", fluid.getNumberOfPhases());
    for (int phase = 0; phase < fluid.getNumberOfPhases(); phase++) {
      System.out.printf("phase.%d.type = %s%n", phase, fluid.getPhase(phase).getPhaseTypeName());
      double[] x = new double[2];
      double[] y = new double[2];
      for (int i = 0; i < 2; i++) {
        x[i] = fluid.getPhase(phase).getComponent(i).getx();
        y[i] = fluid.getPhase(phase).getComponent(i).getx() * fluid.getPhase(phase).getComponent(i).getK();
      }
      vector("phase." + phase + ".x", x);
      vector("phase." + phase + ".k", y);
    }
    for (int phase = 0; phase < fluid.getNumberOfPhases(); phase++) {
      System.out.printf("phase.%d.beta = %.17g%n", phase, fluid.getPhase(phase).getBeta());
    }
  }
}

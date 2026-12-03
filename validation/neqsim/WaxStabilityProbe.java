// The wax stability trial `TPmultiflashWAX.stabilityAnalysis` runs before the flash.
//
//   javac -proc:none -cp neqsim-0e34f48.jar WaxStabilityProbe.java
//   java -cp .:neqsim-0e34f48.jar WaxStabilityProbe > captures/wax_stability_probe.tsv
//
// **It is the seed the model phases need.** A wax component model whose coefficient reads the
// phase's own composition has no path to the wax state from the feed's composition, so the
// class tests each candidate - the heaviest and lightest hydrocarbons and every non-hydrocarbon
// - with a tangent-plane iteration, and the first candidate whose distance is below `-1e-8`
// seeds the wax phase with its converged composition and the candidate's feed fraction.
//
// The probe replicates the method's arithmetic outside the class, because the class's own
// `stabilityAnalysis` is public only as a side effect on a system: `d` is read from the *feed's*
// phase 0 and each trial is an `init(1, 5)` on a clone.

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class WaxStabilityProbe {

  private static final String[] MODELS = {"Pedersen", "Won", "Wilson", "Coutinho"};
  private static final double[] TEMPERATURES = {265.0, 250.0, 230.0, 220.0};

  private static void row(String key, double value) {
    System.out.printf("%s = %.17g%n", key, value);
  }

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    for (String model : MODELS) {
      for (double temperature : TEMPERATURES) {
        report(model, temperature, 5.0);
      }
    }
  }

  private static SystemInterface build(String model) {
    SystemInterface system = new SystemSrkEos(320.0, 5.0);
    system.addComponent("methane", 70.0);
    system.addComponent("n-heptane", 10.0);
    system.addComponent("nc14", 10.0);
    system.addComponent("nc20", 10.0);
    system.setMixingRule(2);
    system.setWaxModelType(model);
    system.addSolidComplexPhase("wax");
    system.setMultiphaseWaxCheck(true);
    system.setMultiPhaseCheck(true);
    system.init(0);
    system.init(1);
    return system;
  }

  private static void report(String model, double temperatureK, double pressureBara) {
    System.out.printf("# stability, %s, T = %.17g K, P = %.17g bara%n", model, temperatureK, pressureBara);
    try {
      SystemInterface system = build(model);
      system.setTemperature(temperatureK);
      system.setPressure(pressureBara);
      system.init(0);
      system.init(1);
      int n = system.getPhase(0).getNumberOfComponents();
      PhaseInterface feedPhase = system.getPhase(0);
      double[] d = new double[n];
      for (int i = 0; i < n; i++) {
        double x = feedPhase.getComponent(i).getx();
        d[i] = x > 1.0e-100
            ? Math.log(x) + feedPhase.getComponent(i).getLogFugacityCoefficient()
            : 0.0;
      }
      row("feed_phase_type", feedPhase.getType() == null ? -1.0 : feedPhase.getType().ordinal());
      for (int i = 0; i < n; i++) {
        row("d[" + feedPhase.getComponent(i).getName() + "]", d[i]);
      }

      for (int candidate = n - 1; candidate >= 0; candidate--) {
        double z = feedPhase.getComponent(candidate).getz();
        if (z <= 1.0e-100) {
          continue;
        }
        SystemInterface trial = system.clone();
        PhaseInterface wax = trial.getPhase(5);
        double sum = 0.0;
        for (int i = 0; i < n; i++) {
          double value = 0.0;
          if (feedPhase.getComponent(i).getz() > 1.0e-100) {
            value = i == candidate ? 1.0 : 1.0e-12;
          }
          wax.getComponent(i).setx(value);
          sum += value;
        }
        for (int i = 0; i < n; i++) {
          wax.getComponent(i).setx(wax.getComponent(i).getx() / sum);
        }

        double[] oldLogW = new double[n];
        double[] logW = new double[n];
        for (int i = 0; i < n; i++) {
          logW[i] = feedPhase.getComponent(i).getz() > 1.0e-100 ? 1.0 : -10000.0;
        }
        double weightSum = 0.0;
        int iterations = 0;
        double err = 1.0;
        while (err > 1.0e-9 && iterations < 100) {
          iterations++;
          trial.init(1, 5);
          err = 0.0;
          for (int i = 0; i < n; i++) {
            oldLogW[i] = logW[i];
            if (feedPhase.getComponent(i).getz() > 1.0e-100) {
              logW[i] = d[i] - Math.log(wax.getComponent(i).getFugacityCoefficient());
            } else {
              logW[i] = -10000.0;
            }
            err += Math.abs(logW[i] - oldLogW[i]);
          }
          weightSum = 0.0;
          for (int i = 0; i < n; i++) {
            weightSum += Math.exp(logW[i]);
          }
          for (int i = 0; i < n; i++) {
            wax.getComponent(i).setx(Math.exp(logW[i]) / weightSum);
          }
        }
        String name = feedPhase.getComponent(candidate).getName();
        row("candidate[" + name + "].iterations", iterations);
        row("candidate[" + name + "].tm", 1.0 - weightSum);
        for (int i = 0; i < n; i++) {
          row("candidate[" + name + "].x[" + feedPhase.getComponent(i).getName() + "]",
              wax.getComponent(i).getx());
          row("candidate[" + name + "].phi[" + feedPhase.getComponent(i).getName() + "]",
              wax.getComponent(i).getFugacityCoefficient());
        }
      }

      // What the class's flash itself does with the seed.
      SystemInterface flashed = build(model);
      flashed.setTemperature(temperatureK);
      flashed.setPressure(pressureBara);
      new ThermodynamicOperations(flashed).TPflash();
      row("flashed.phases", flashed.getNumberOfPhases());
      for (int p = 0; p < flashed.getNumberOfPhases(); p++) {
        row("flashed.phase[" + p + "].beta", flashed.getPhase(p).getBeta());
      }
    } catch (Exception error) {
      System.out.printf("# failed: %s: %s%n", error.getClass().getSimpleName(), error.getMessage());
    }
    System.out.println();
  }
}

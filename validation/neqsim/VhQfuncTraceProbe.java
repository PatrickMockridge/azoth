package neqsim.thermodynamicoperations.flashops;

import java.util.Locale;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * The `VHflashQfunc.solveQ` loop step by step, with its own derivatives printed beside each
 * iterate. Diagnostic for `validation/neqsim/FlashBreadthProbe.java`'s case state.
 */
public final class VhQfuncTraceProbe {

  private VhQfuncTraceProbe() {}

  private static SystemInterface binary(double t, double pbar) {
    SystemInterface system = new SystemPrEos(t, pbar);
    system.addComponent("methane", 0.6);
    system.addComponent("n-butane", 0.4);
    system.setMixingRule("classic");
    system.setAttractiveTerm(1);
    return system;
  }

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    SystemInterface state = binary(330.0, 25.0);
    new ThermodynamicOperations(state).TPflash();
    state.init(3);
    double vSpec = state.getVolume();
    double hSpec = state.getEnthalpy();
    System.out.printf(Locale.ROOT, "Vspec %.17g%nHspec %.17g%n", vSpec, hSpec);

    SystemInterface system = binary(300.0, 12.5);
    VHflashQfunc q = new VHflashQfunc(system, vSpec, hSpec);
    q.tpFlash.run();
    double temperature = system.getTemperature();
    double pressure = system.getPressure();
    System.out.println("iter\tT\tP\tV\tH\tCp\tdVdP\tdVdT\tQp\tQt\tdQdPP\tdQdTT\tdQdTP");
    double residual = Double.NaN;
    for (int iteration = 1; iteration <= 500; iteration++) {
      system.init(3);
      double volume = system.getVolume();
      double enthalpy = system.getEnthalpy();
      double cp = system.getCp();
      double dVdP = system.getdVdPtn();
      double dVdT = system.getdVdTpn();
      double qp = q.calcdQdP();
      double qt = q.calcdQdT();
      double dQdPP = q.calcdQdPP();
      double dQdTT = q.calcdQdTT();
      double dQdTP = q.calcdQdTP();
      System.out.printf(Locale.ROOT,
          "%d\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g\t%.17g%n",
          iteration, temperature, pressure, volume, enthalpy, cp, dVdP, dVdT, qp, qt, dQdPP, dQdTT,
          dQdTP);

      double det = dQdTT * dQdPP - dQdTP * dQdTP;
      double deltaT;
      double deltaP;
      if (Math.abs(det) > 1e-20) {
        deltaT = (-qt * dQdPP + qp * dQdTP) / det;
        deltaP = (-qp * dQdTT + qt * dQdTP) / det;
      } else {
        deltaT = Math.abs(dQdTT) > 1e-20 ? -qt / dQdTT : 0.0;
        deltaP = Math.abs(dQdPP) > 1e-20 ? -qp / dQdPP : 0.0;
      }
      double factor = iteration / (iteration + 5.0);
      double maxDeltaT = 0.2 * temperature;
      double maxDeltaP = 0.3 * pressure;
      if (Math.abs(deltaT) > maxDeltaT) {
        deltaT = Math.signum(deltaT) * maxDeltaT;
      }
      if (Math.abs(deltaP) > maxDeltaP) {
        deltaP = Math.signum(deltaP) * maxDeltaP;
      }
      double newTemperature = temperature + factor * deltaT;
      double newPressure = pressure + factor * deltaP;
      if (newTemperature <= 0 || newTemperature > 2000) {
        newTemperature = newTemperature <= 0 ? temperature * 0.9 : temperature * 1.1;
      }
      if (newPressure <= 0 || newPressure > 1000) {
        newPressure = newPressure <= 0 ? pressure * 0.9 : pressure * 1.1;
      }
      residual = Math.abs((newPressure - pressure) / newPressure)
          + Math.abs((newTemperature - temperature) / newTemperature);
      temperature = newTemperature;
      pressure = newPressure;
      system.setPressure(pressure);
      system.setTemperature(temperature);
      q.tpFlash.run();
      if (residual <= 1e-9) {
        System.out.printf(Locale.ROOT, "stop %.17g at %d: T %.17g P %.17g%n", residual, iteration,
            temperature, pressure);
        return;
      }
    }
    System.out.printf(Locale.ROOT, "cap %.17g: T %.17g P %.17g%n", residual, temperature, pressure);
  }
}

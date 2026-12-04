package neqsim.thermodynamicoperations.flashops;

import java.util.Locale;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * The `VHflashQfunc.run` answer at the state `FlashBreadthProbe` uses, with the Q-function
 * quartet at the solution. The class's coupled Newton is internal, so this prints the
 * specification and the residuals the solver closes rather than its iterates.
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
    q.run();

    double temperature = system.getTemperature();
    double pressure = system.getPressure();
    double volume = system.getVolume();
    double enthalpy = system.getEnthalpy();
    double enthalpyScale = Math.max(Math.abs(hSpec), system.getTotalNumberOfMoles());
    System.out.printf(Locale.ROOT,
        "P_bar %.17g%nT_K %.17g%nV_m3 %.17g%nH_J %.17g%n", pressure, temperature, volume, enthalpy);
    System.out.printf(Locale.ROOT, "residual_V %.17g%nresidual_H %.17g%n",
        Math.abs(volume - vSpec) / vSpec, Math.abs(enthalpy - hSpec) / enthalpyScale);
    System.out.printf(Locale.ROOT, "Qp %.17g%nQt %.17g%n", q.calcdQdP(), q.calcdQdT());
    System.out.printf(Locale.ROOT, "dQdPP %.17g%ndQdTT %.17g%ndQdTP %.17g%n", q.calcdQdPP(),
        q.calcdQdTT(), q.calcdQdTP());
  }
}

package neqsim.thermodynamicoperations.flashops;

import java.util.Locale;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * The `VHflashQfunc.run` answers: the 330 K/25 bar methane/n-butane state, the class's own
 * `main` state, the volume and enthalpy bases, and the class's refusal of a non-positive
 * volume. The coupled Newton is internal, so this prints the specification, the answer and
 * the residuals the solver closes.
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

  private static void answer(String label, SystemInterface solution, double vSpec, double hSpec) {
    double volume = solution.getVolume();
    double enthalpy = solution.getEnthalpy();
    double enthalpyScale = Math.max(Math.abs(hSpec), solution.getTotalNumberOfMoles());
    System.out.printf(Locale.ROOT, "%s_P_bar %.17g%n", label, solution.getPressure());
    System.out.printf(Locale.ROOT, "%s_T_K %.17g%n", label, solution.getTemperature());
    System.out.printf(Locale.ROOT, "%s_V %.17g%n", label, volume);
    System.out.printf(Locale.ROOT, "%s_H %.17g%n", label, enthalpy);
    System.out.printf(Locale.ROOT, "%s_residual_V %.17g%n", label,
        Math.abs(volume - vSpec) / vSpec);
    System.out.printf(Locale.ROOT, "%s_residual_H %.17g%n", label,
        Math.abs(enthalpy - hSpec) / enthalpyScale);
  }

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);

    // The 330 K / 25 bar state the flash-breadth capture uses.
    SystemInterface state = binary(330.0, 25.0);
    new ThermodynamicOperations(state).TPflash();
    state.init(3);
    double vSpec = state.getVolume();
    double hSpec = state.getEnthalpy();
    double moles = state.getTotalNumberOfMoles();
    System.out.printf(Locale.ROOT, "Vspec %.17g%nHspec %.17g%n", vSpec, hSpec);
    System.out.printf(Locale.ROOT, "moles %.17g%n", moles);
    System.out.printf(Locale.ROOT, "volume_raw %.17g%n", vSpec);
    System.out.printf(Locale.ROOT, "molar_volume_raw %.17g%n", vSpec / moles);
    System.out.printf(Locale.ROOT, "molar_volume_si %.17g%n", vSpec / moles / 1.0e5);
    System.out.printf(Locale.ROOT, "molar_enthalpy_raw %.17g%n", hSpec / moles);
    System.out.printf(Locale.ROOT, "phase_count %.17g%n", (double) state.getNumberOfPhases());

    SystemInterface system = binary(300.0, 12.5);
    VHflashQfunc q = new VHflashQfunc(system, vSpec, hSpec);
    q.run();
    answer("answer", system, vSpec, hSpec);
    System.out.printf(Locale.ROOT, "Qp %.17g%nQt %.17g%n", q.calcdQdP(), q.calcdQdT());
    System.out.printf(Locale.ROOT, "dQdPP %.17g%ndQdTT %.17g%ndQdTP %.17g%n", q.calcdQdPP(),
        q.calcdQdTT(), q.calcdQdTP());

    // The class's own main state: SRK methane/ethane/n-heptane at 55 C and 50 bara, asked
    // back from 90 % of its volume and 110 % of its enthalpy.
    SystemInterface mainState = new SystemSrkEos(273.15 + 55.0, 50.0);
    mainState.addComponent("methane", 31.0);
    mainState.addComponent("ethane", 4.0);
    mainState.addComponent("n-heptane", 0.2);
    mainState.init(0);
    ThermodynamicOperations mainOps = new ThermodynamicOperations(mainState);
    mainOps.TPflash();
    mainState.init(3);
    double mainVSpec = 0.9 * mainState.getVolume();
    double mainHSpec = 1.1 * mainState.getEnthalpy();
    System.out.printf(Locale.ROOT, "main_Vspec %.17g%nmain_Hspec %.17g%n", mainVSpec,
        mainHSpec);
    mainOps.VHflash(mainVSpec, mainHSpec);
    answer("main", mainState, mainVSpec, mainHSpec);

    // The same protocol on Peng-Robinson, which is the port's default fluid.
    SystemInterface prMain = new SystemPrEos(273.15 + 55.0, 50.0);
    prMain.addComponent("methane", 31.0);
    prMain.addComponent("ethane", 4.0);
    prMain.addComponent("n-heptane", 0.2);
    prMain.setMixingRule("classic");
    prMain.init(0);
    ThermodynamicOperations prOps = new ThermodynamicOperations(prMain);
    prOps.TPflash();
    prMain.init(3);
    double prVSpec = 0.9 * prMain.getVolume();
    double prHSpec = 1.1 * prMain.getEnthalpy();
    double prMoles = prMain.getTotalNumberOfMoles();
    System.out.printf(Locale.ROOT, "main_pr_Vspec %.17g%nmain_pr_Hspec %.17g%n", prVSpec,
        prHSpec);
    System.out.printf(Locale.ROOT, "main_pr_moles %.17g%n", prMoles);
    System.out.printf(Locale.ROOT, "main_pr_molar_volume_si %.17g%n", prVSpec / prMoles / 1.0e5);
    System.out.printf(Locale.ROOT, "main_pr_molar_enthalpy %.17g%n", prHSpec / prMoles);
    prOps.VHflash(prVSpec, prHSpec);
    answer("main_pr", prMain, prVSpec, prHSpec);

    // The class refuses a non-positive volume before it flashes.
    SystemInterface refused = binary(300.0, 12.5);
    VHflashQfunc bad = new VHflashQfunc(refused, -1.0, hSpec);
    try {
      bad.run();
      System.out.println("refusal_type none");
    } catch (RuntimeException ex) {
      System.out.printf(Locale.ROOT, "refusal_type %s%n", ex.getClass().getSimpleName());
      System.out.printf(Locale.ROOT, "refusal_message %s%n", ex.getMessage());
    }
  }
}

// `eos.classic_t_phase`: the classic-T mixing rule's binary interaction parameters.
//
// Builds `SystemSrkEos` and `SystemPrEos` with `setMixingRule(8)` and `setMixingRule(12)`
// and prints the `ClassicSRKT` interaction parameter and its temperature derivatives for
// every non-zero `KIJTSRK`/`KIJTPR` pair, a zero-slope control, forward and reverse order,
// and phase states for both cubics and both forms. The phase-state rows are the oracle for
// `eos.classic_t_phase`; the pair rows pin the table and the two formulas.
//
//     javac -proc:none -cp neqsim-d9957c3.jar ClassicTMixingProbe.java
//     java -cp .:neqsim-d9957c3.jar ClassicTMixingProbe
//       > captures/classic_t_mixing_probe.tsv

import java.lang.reflect.Method;
import java.util.Locale;
import neqsim.thermo.component.ComponentEos;
import neqsim.thermo.mixingrule.EosMixingRulesInterface;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSrkEos;

public final class ClassicTMixingProbe {

  private ClassicTMixingProbe() {}

  private static final double[] TEMPERATURES = {250.0, 300.0, 400.0};

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-58s %.17g%n", label, value);
  }

  private static SystemInterface system(String cubic, String[] names, double[] z, double t, double p,
      int mixingRule) {
    SystemInterface fluid =
        cubic.equals("srk") ? new SystemSrkEos(t, p) : new SystemPrEos(t, p);
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], z[i]);
    }
    fluid.createDatabase(true);
    fluid.setMixingRule(mixingRule);
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    return fluid;
  }

  private static double call(Method method, Object target, Object... args) {
    try {
      return ((Double) method.invoke(target, args)).doubleValue();
    } catch (Exception ex) {
      throw new RuntimeException(ex);
    }
  }

  private static void interactions(String cubic, String[] names, double[] z) {
    for (int mixingRule : new int[] {8, 12}) {
      String form = mixingRule == 8 ? "relative" : "inverse";
      SystemInterface fluid = system(cubic, names, z, 300.0, 50.0, mixingRule);
      PhaseInterface phase = fluid.getPhase(0);
      EosMixingRulesInterface rule = ((PhaseEos) phase).getEosMixingRule();
      try {
        Method kij = rule.getClass().getMethod("getkij", double.class, int.class, int.class);
        Method dk = rule.getClass().getMethod("getkijdT", double.class, int.class, int.class);
        Method d2k = rule.getClass().getMethod("getkijdTdT", double.class, int.class, int.class);
        String prefix = cubic + "_" + form + "_" + names[0] + "_" + names[1];
        System.out.printf(Locale.ROOT, "%-58s %s%n", prefix + "_mixing_rule_name",
            rule.getClass().getSimpleName());
        for (double t : TEMPERATURES) {
          row(prefix + "_kij_at_" + t, call(kij, rule, t, 0, 1));
          row(prefix + "_dkijdT_at_" + t, call(dk, rule, t, 0, 1));
          row(prefix + "_d2kijdT2_at_" + t, call(d2k, rule, t, 0, 1));
        }
        row(prefix + "_forward_reverse_same_kij", call(kij, rule, 300.0, 1, 0) - call(kij, rule, 300.0, 0, 1));
        row(prefix + "_diagonal_kij", call(kij, rule, 300.0, 0, 0));
      } catch (NoSuchMethodException ex) {
        System.out.printf(Locale.ROOT, "%-58s %s%n", "method_missing", ex.getMessage());
      }
      System.out.println();
    }
  }

  private static void state(String label, String cubic, int mixingRule, String[] names, double[] z,
      double t, double p, PhaseType type) {
    System.out.println("=== " + label);
    try {
      SystemInterface fluid = system(cubic, names, z, t, p, mixingRule);
      fluid.setPhaseType(0, type);
      fluid.init(3);
      PhaseInterface phase = fluid.getPhase(0);
      EosMixingRulesInterface rule = ((PhaseEos) phase).getEosMixingRule();
      Method kij = rule.getClass().getMethod("getkij", double.class, int.class, int.class);
      row("T_K", phase.getTemperature());
      row("P_bar", phase.getPressure());
      System.out.printf(Locale.ROOT, "%-58s %s%n", "phase_type_name", phase.getType().toString());
      row("Z", phase.getZ());
      row("molar_volume_m3_per_mol", phase.getMolarVolume() * 1.0e-5);
      row("HresTP_J_per_mol", phase.getHresTP());
      row("SresTP_J_per_molK", phase.getSresTP());
      row("Cpres_J_per_molK", phase.getCpres());
      row("kij_01", call(kij, rule, t, 0, 1));
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentEos comp = (ComponentEos) phase.getComponent(i);
        row("ln_phi_" + i, comp.getLogFugacityCoefficient());
      }
    } catch (Throwable ex) {
      System.out.printf(Locale.ROOT, "%-58s %s: %s%n", "failed",
          ex.getClass().getSimpleName(), ex.getMessage());
    }
    System.out.println();
  }

  public static void main(String[] args) {
    String[] srkPairs = {"water", "MEGPVTsim19", "mercury", "MEG", "mercury", "water", "mercury",
        "methanol", "mercury", "ethanol", "mercury", "1-propanol", "mercury", "TEG", "mercury",
        "MEA", "mercury", "MDEA", "methane", "ethane"};
    double[] half = {0.5, 0.5};
    for (int i = 0; i < srkPairs.length; i += 2) {
      String[] names = {srkPairs[i], srkPairs[i + 1]};
      interactions("srk", names, half);
    }

    String[] prPairs = {"water", "methane", "CO2", "water", "water", "ethane", "mercury", "MEG",
        "mercury", "water", "mercury", "methanol", "mercury", "ethanol", "mercury", "1-propanol",
        "mercury", "TEG", "mercury", "MEA", "mercury", "MDEA", "methane", "ethane"};
    for (int i = 0; i < prPairs.length; i += 2) {
      String[] names = {prPairs[i], prPairs[i + 1]};
      interactions("pr", names, half);
    }

    // Phase states with a non-zero slope, and a zero-slope control.
    String[] waterMethane = {"water", "methane"};
    double[] waterMethaneZ = {0.1, 0.9};
    for (int mixingRule : new int[] {8, 12}) {
      String form = mixingRule == 8 ? "relative" : "inverse";
      state("pr_" + form + "_water_methane_350K_50bar_gas", "pr", mixingRule, waterMethane,
          waterMethaneZ, 350.0, 50.0, PhaseType.GAS);
    }

    String[] waterMeg = {"water", "MEGPVTsim19"};
    double[] waterMegZ = {0.5, 0.5};
    for (int mixingRule : new int[] {8, 12}) {
      String form = mixingRule == 8 ? "relative" : "inverse";
      state("srk_" + form + "_water_megpvtsim19_300K_1bar_liq", "srk", mixingRule, waterMeg,
          waterMegZ, 300.0, 1.0, PhaseType.LIQUID);
    }

    String[] methaneEthane = {"methane", "ethane"};
    double[] methaneEthaneZ = {0.7, 0.3};
    for (int mixingRule : new int[] {8, 12}) {
      String form = mixingRule == 8 ? "relative" : "inverse";
      state("pr_" + form + "_methane_ethane_300K_50bar_gas", "pr", mixingRule, methaneEthane,
          methaneEthaneZ, 300.0, 50.0, PhaseType.GAS);
      state("srk_" + form + "_methane_ethane_300K_50bar_gas", "srk", mixingRule, methaneEthane,
          methaneEthaneZ, 300.0, 50.0, PhaseType.GAS);
    }
  }
}

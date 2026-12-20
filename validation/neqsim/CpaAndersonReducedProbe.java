import neqsim.thermo.component.ComponentCPAInterface;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.mixingrule.CPAMixingRulesInterface;
import neqsim.thermo.phase.PhaseCPAInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseSrkCPAandersonReduced;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermo.system.SystemSrkCPAstatoilAndersonReduced;

/**
 * The Statoil simplified CPA and its site-reduced Anderson-accelerated solver at the same
 * states. The equations of state must agree; the reduced system's profiling counters show
 * whether its own solve ran or the parent solver was used.
 */
public final class CpaAndersonReducedProbe {

  private CpaAndersonReducedProbe() {}

  private static void row(String key, Object value) {
    System.out.printf("%s\t%s%n", key, value);
  }

  private static void state(String label, String[] names, double[] z, double t, double pBar,
      PhaseType pt, boolean reduced) {
    SystemInterface system = reduced ? new SystemSrkCPAstatoilAndersonReduced(t, pBar)
        : new SystemSrkCPAstatoil(t, pBar);
    double total = 0.0;
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
      total += z[i];
    }
    system.setMixingRule(10);
    system.init(0);

    system.setPhaseType(0, pt);
    system.init(1);
    system.init(2);
    PhaseInterface phase = system.getPhase(0);

    System.out.println("=== " + label + (reduced ? "_reduced" : "_standard"));
    row("system", system.getClass().getName());
    row("phase", phase.getClass().getName());
    row("model", system.getModelName());
    row("mixing_rule_class", ((PhaseCPAInterface) phase).getCpaMixingRule().getClass().getName());
    row("total_sites", ((PhaseCPAInterface) phase).getTotalNumberOfAccociationSites());
    row("Z", phase.getZ());
    row("v_molar_m3_per_mol", phase.getMolarVolume() * 1.0e-5 / phase.getNumberOfMolesInPhase());
    row("h_res_J_per_mol", phase.getHresTP());
    row("s_res_J_per_molK", phase.getSresTP());
    row("gcpa", ((PhaseCPAInterface) phase).getGcpa());
    row("hcpatot", ((PhaseCPAInterface) phase).getHcpatot());
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface c = phase.getComponent(i);
      row("comp." + i + ".class", c.getClass().getName());
      row("comp." + i + ".name", c.getComponentName());
      row("comp." + i + ".sites", c.getNumberOfAssociationSites());
      row("comp." + i + ".ln_phi", Math.log(c.getFugacityCoefficient()));
      double[] xs = ((ComponentCPAInterface) c).getXsite();
      for (int s = 0; s < xs.length; s++) {
        row("comp." + i + ".X[" + s + "]", xs[s]);
      }
    }
    if (reduced) {
      row("profile", PhaseSrkCPAandersonReduced.getProfileSummary());
      PhaseSrkCPAandersonReduced.resetProfileCounters();
    }
    System.out.println();
  }

  private static void pair(String label, String[] names, double[] z, double t, double pBar,
      PhaseType pt) {
    state(label, names, z, t, pBar, pt, false);
    PhaseSrkCPAandersonReduced.resetProfileCounters();
    state(label, names, z, t, pBar, pt, true);
  }

  public static void main(String[] args) {
    System.out.println(
        "# azoth CpaAndersonReducedProbe - SystemSrkCPAstatoil and SystemSrkCPAstatoilAndersonReduced.");
    String[] wm = {"water", "methanol"};
    double[] wmz = {0.6, 0.4};
    pair("water_methanol_356K_1bar_liquid", wm, wmz, 356.0, 1.0, PhaseType.LIQUID);
    pair("water_methanol_356K_1bar_gas", wm, wmz, 356.0, 1.0, PhaseType.GAS);
    pair("water_methanol_340K_1bar_liquid", wm, wmz, 340.0, 1.0, PhaseType.LIQUID);
    pair("water_methanol_340K_1bar_gas", wm, wmz, 340.0, 1.0, PhaseType.GAS);

    pair("water_meg_300K_20bar_liquid", new String[] {"water", "MEG"}, new double[] {0.5, 0.5},
        300.0, 20.0, PhaseType.LIQUID);
    pair("methane_water_300K_50bar_gas", new String[] {"methane", "water"},
        new double[] {0.9, 0.1}, 300.0, 50.0, PhaseType.GAS);
    pair("methane_ethane_300K_50bar_gas", new String[] {"methane", "ethane"},
        new double[] {0.9, 0.1}, 300.0, 50.0, PhaseType.GAS);
    pair("water_300K_10bar_liquid", new String[] {"water"}, new double[] {1.0}, 300.0, 10.0,
        PhaseType.LIQUID);
    pair("methanol_300K_10bar_liquid", new String[] {"methanol"}, new double[] {1.0}, 300.0, 10.0,
        PhaseType.LIQUID);
  }
}

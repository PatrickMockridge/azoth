import neqsim.thermo.component.ComponentCPAInterface;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseCPAInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.phase.PhaseUMRCPA;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrCPA;

/**
 * The pinned SystemPrCPA as a direct phase state: its classes, the phase's own site count,
 * the fitted state, and the association fields the existing PR-CPA case could not read
 * before the upstream repair.
 */
public final class PrCpaSystemProbe {

  private PrCpaSystemProbe() {}

  private static void row(String key, Object value) {
    System.out.printf("%s\t%s%n", key, value);
  }

  private static void state(String label, String[] names, double[] z, double t, double pBar,
      PhaseType pt) {
    SystemInterface system = new SystemPrCPA(t, pBar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], z[i]);
    }
    system.setMixingRule(10);
    system.init(0);
    system.setPhaseType(0, pt);
    system.init(1);
    system.init(2);
    PhaseInterface phase = system.getPhase(0);
    PhaseUMRCPA cpa = (PhaseUMRCPA) phase;

    System.out.println("=== " + label);
    row("system", system.getClass().getName());
    row("phase", phase.getClass().getName());
    row("model", system.getModelName());
    row("phase_model", phase.getModelName());
    row("mixing_rule_class", ((PhaseCPAInterface) phase).getCpaMixingRule().getClass().getName());
    row("total_sites", ((PhaseCPAInterface) phase).getTotalNumberOfAccociationSites());
    row("Z", phase.getZ());
    row("v_molar_m3_per_mol", phase.getMolarVolume() * 1.0e-5 / phase.getNumberOfMolesInPhase());
    row("h_res_J_per_mol", phase.getHresTP());
    row("s_res_J_per_molK", phase.getSresTP());
    row("gcpa", ((PhaseCPAInterface) phase).getGcpa());
    row("hcpatot", ((PhaseCPAInterface) phase).getHcpatot());
    row("FCPA", cpa.FCPA());
    row("dFCPAdV", cpa.dFCPAdV());
    row("dFCPAdVdV", cpa.dFCPAdVdV());
    row("dFCPAdVdVdV", cpa.dFCPAdVdVdV());
    row("dFdV", cpa.dFdV());
    row("dFdVdV", cpa.dFdVdV());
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
    System.out.println();
  }

  public static void main(String[] args) {
    System.out.println("# azoth PrCpaSystemProbe - pinned SystemPrCPA as a direct phase state.");
    System.out.println(
        "# mixing rule 10 (CPA_Radoch), setPhaseType then init(1) and init(2), as in the other phase probes.");
    state("water_methanol_300K_100bar_liquid", new String[] {"water", "methanol"},
        new double[] {0.6, 0.4}, 300.0, 100.0, PhaseType.LIQUID);
    state("water_methanol_356K_1bar_liquid", new String[] {"water", "methanol"},
        new double[] {0.6, 0.4}, 356.0, 1.0, PhaseType.LIQUID);
    state("water_methanol_356K_1bar_gas", new String[] {"water", "methanol"},
        new double[] {0.6, 0.4}, 356.0, 1.0, PhaseType.GAS);
    state("water_methanol_340K_1bar_liquid", new String[] {"water", "methanol"},
        new double[] {0.6, 0.4}, 340.0, 1.0, PhaseType.LIQUID);
    state("water_meg_300K_20bar_liquid", new String[] {"water", "MEG"},
        new double[] {0.5, 0.5}, 300.0, 20.0, PhaseType.LIQUID);
    state("methane_water_300K_50bar_gas", new String[] {"methane", "water"},
        new double[] {0.9, 0.1}, 300.0, 50.0, PhaseType.GAS);
    state("pure_water_300K_10bar_liquid", new String[] {"water"}, new double[] {1.0}, 300.0, 10.0,
        PhaseType.LIQUID);
  }
}

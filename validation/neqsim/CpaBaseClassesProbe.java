import neqsim.thermo.component.ComponentCPAInterface;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.component.ComponentSrkCPA;
import neqsim.thermo.component.ComponentUMRCPA;
import neqsim.thermo.mixingrule.CPAMixingRulesInterface;
import neqsim.thermo.phase.PhaseCPAInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPA;
import neqsim.thermo.system.SystemUMRCPAEoS;

/**
 * The system, phase and component classes the existing CPA models build, with the values
 * their source members must cover. The state numbers are the captures already used by
 * srk_cpa_phase and umr_cpa_phase; this probe records the construction path beside them.
 */
public final class CpaBaseClassesProbe {

  private CpaBaseClassesProbe() {}

  private static void row(String key, Object value) {
    System.out.printf("%s\t%s%n", key, value);
  }

  private static void srk() {
    double t = 300.0;
    double p = 100.0;
    SystemInterface system = new SystemSrkCPA(t, p);
    system.addComponent("water", 0.6);
    system.addComponent("methanol", 0.4);
    system.setMixingRule(10);
    system.init(0);
    system.init(1);
    system.init(2);

    PhaseInterface phase = system.getPhase(0);
    System.out.println("=== srk_cpa_water_methanol_300K_100bar");
    row("system", system.getClass().getName());
    row("phase", phase.getClass().getName());
    row("component0", phase.getComponent(0).getClass().getName());
    row("component1", phase.getComponent(1).getClass().getName());
    row("model", system.getModelName());
    row("Z", phase.getZ());
    row("v_molar_m3_per_mol", phase.getMolarVolume() * 1.0e-5 / phase.getNumberOfMolesInPhase());
    row("total_sites", ((PhaseCPAInterface) phase).getTotalNumberOfAccociationSites());
    row("gcpa", ((PhaseCPAInterface) phase).getGcpa());
    row("hcpatot", ((PhaseCPAInterface) phase).getHcpatot());
    row("mixing_rule_class", ((PhaseCPAInterface) phase).getCpaMixingRule().getClass().getName());
    CPAMixingRulesInterface rule = ((PhaseCPAInterface) phase).getCpaMixingRule();
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentSrkCPA c = (ComponentSrkCPA) phase.getComponent(i);
      row("comp." + i + ".name", c.getComponentName());
      row("comp." + i + ".scheme", c.getAssociationScheme());
      row("comp." + i + ".sites", c.getNumberOfAssociationSites());
      row("comp." + i + ".calca", c.calca());
      row("comp." + i + ".calcb", c.calcb());
      row("comp." + i + ".volume_correction", c.getVolumeCorrection());
      row("comp." + i + ".ln_phi", Math.log(c.getFugacityCoefficient()));
      double[] xs = ((ComponentCPAInterface) c).getXsite();
      for (int s = 0; s < xs.length; s++) {
        row("comp." + i + ".X[" + s + "]", xs[s]);
      }
    }
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      for (int j = 0; j < phase.getNumberOfComponents(); j++) {
        row("bond[" + i + "][" + j + "]",
            ((PhaseCPAInterface) phase).getCrossAssosiationScheme(i, j, 0, 0));
        row("delta_nog[" + i + "][" + j + "]", rule.calcDeltaNog(0, 0, i, j, phase,
            phase.getTemperature(), phase.getPressure(), phase.getNumberOfComponents()));
      }
    }
    System.out.println();
  }

  private static void umr() {
    double t = 298.15;
    double p = 70.0;
    SystemInterface system = new SystemUMRCPAEoS(t, p);
    system.addComponent("methane", 0.98);
    system.addComponent("water", 0.02);
    system.setMixingRule("HV", "UNIFAC_UMRPRU");
    system.init(0);
    system.init(1);
    system.init(2);

    PhaseInterface phase = system.getPhase(0);
    System.out.println("=== umr_cpa_methane_water_298.15K_70bar");
    row("system", system.getClass().getName());
    row("phase", phase.getClass().getName());
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface c = phase.getComponent(i);
      row("comp." + i + ".class", c.getClass().getName());
      row("comp." + i + ".name", c.getComponentName());
      row("comp." + i + ".scheme", c.getAssociationScheme());
      row("comp." + i + ".sites", c.getNumberOfAssociationSites());
      if (c instanceof ComponentUMRCPA) {
        row("comp." + i + ".volume_correction", ((ComponentUMRCPA) c).getVolumeCorrection());
      }
    }
    row("Z", phase.getZ());
    row("v_molar_m3_per_mol", phase.getMolarVolume() * 1.0e-5 / phase.getNumberOfMolesInPhase());
    row("total_sites", ((PhaseCPAInterface) phase).getTotalNumberOfAccociationSites());
    System.out.println();
  }

  public static void main(String[] args) {
    System.out.println("# azoth CpaBaseClassesProbe - NeqSim master's construction paths.");
    srk();
    umr();
  }
}

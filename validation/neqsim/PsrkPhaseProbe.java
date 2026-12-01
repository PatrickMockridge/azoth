// The oracle for `eos.psrk_phase`: `SystemPsrkEos` is SRK with
// `attractiveTermNumber = 4`, and term 4 is `AttractiveTermMatCop`, not a PSRK
// mixing rule. The installed parameters after init(0) decide whether the
// constructor's `MC1` survives or is replaced by the omega-derived `m`.
//
// The class also sets no mixing rule of its own; NeqSim's own examples call
// `setMixingRule("HV", "UNIFAC_PSRK")` afterwards, which is the mixing-rule
// plumbing the register marks `tier1.mixing_rules.internal`, not this row. The
// classic block is the port target; the HV block is printed as evidence and is
// not carried.
//
//     javac -proc:none -cp neqsim-0e34f48.jar PsrkPhaseProbe.java
//     java -cp .:neqsim-0e34f48.jar PsrkPhaseProbe > captures/psrk_phase_probe.tsv

import java.util.Locale;
import neqsim.thermo.component.ComponentEos;
import neqsim.thermo.component.attractiveeosterm.AttractiveTermInterface;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPsrkEos;

public final class PsrkPhaseProbe {

  private PsrkPhaseProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-44s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-44s %s%n", label, value);
  }

  private static SystemInterface build(String rule, double temperature, double pressure, PhaseType type) {
    SystemInterface fluid = new SystemPsrkEos(temperature, pressure);
    fluid.addComponent("methane", 0.7);
    fluid.addComponent("ethane", 0.3);
    fluid.createDatabase(true);
    fluid.setMixingRule(rule);
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, type);
    fluid.init(3);
    return fluid;
  }

  private static void state(String label, SystemInterface fluid) {
    System.out.println("=== " + label);
    PhaseInterface p = fluid.getPhase(0);
    row("class", p.getClass().getSimpleName());
    row("type", p.getType().toString());
    row("n_components", p.getNumberOfComponents());
    row("n_phase", p.getNumberOfMolesInPhase());
    row("T_K", p.getTemperature());
    row("P_bar", p.getPressure());
    row("Z", p.getZ());
    row("density_kg_per_m3", p.getDensity());
    row("molar_volume_internal", p.getMolarVolume());
    row("molar_volume_m3_per_mol", p.getMolarVolume() * 1.0e-5);
    row("total_volume_internal", p.getTotalVolume());
    row("A", p.getA());
    row("B", p.getB());
    row("HresTP_J_per_mol", p.getHresTP());
    row("SresTP_J_per_molK", p.getSresTP());
    row("Cpres_J_per_molK", p.getCpres());
    if (p instanceof PhaseEos eos) {
      row("mixing_rule_class", eos.getMixingRule().getClass().getSimpleName());
    }
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      ComponentEos c = (ComponentEos) p.getComponent(i);
      AttractiveTermInterface term = c.getAttractiveParameter();
      String prefix = "comp." + i + ".";
      row(prefix + "name", c.getComponentName());
      row(prefix + "x", c.getx());
      row(prefix + "tc_K", c.getTC());
      row(prefix + "pc_bar", c.getPC());
      row(prefix + "omega", c.getAcentricFactor());
      row(prefix + "attractive_term_number", c.getAttractiveTermNumber());
      row(prefix + "term_class", term.getClass().getSimpleName());
      row(prefix + "term_n_parameters", term.getNumberOfParameters());
      for (int k = 0; k < term.getNumberOfParameters(); k++) {
        row(prefix + "term_parameter." + k, term.getParameters(k));
      }
      row(prefix + "a", c.geta());
      row(prefix + "aT", c.getaT());
      row(prefix + "aDiffT", c.getaDiffT());
      row(prefix + "b", c.getb());
      row(prefix + "Bi", c.getBi());
      row(prefix + "Ai", c.getAi());
      row(prefix + "ln_phi", c.getLogFugacityCoefficient());
      double tc = c.getTC();
      for (double tr : new double[] {0.7, 0.9, 1.0, 1.1, 1.5}) {
        row(prefix + "alpha_at_Tr_" + tr, term.alpha(tr * tc));
      }
    }
    System.out.println();
  }

  public static void main(String[] args) {
    state("psrk_classic_300K_50bar_gas", build("classic", 300.0, 50.0, PhaseType.GAS));
    state("psrk_classic_150K_50bar_liquid", build("classic", 150.0, 50.0, PhaseType.LIQUID));
    try {
      state("psrk_hv_unifac_psrk_300K_50bar_gas", build("HV", 300.0, 50.0, PhaseType.GAS));
    } catch (RuntimeException ex) {
      System.out.println("=== psrk_hv_unifac_psrk_300K_50bar_gas");
      row("failed", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      System.out.println();
    }
  }
}

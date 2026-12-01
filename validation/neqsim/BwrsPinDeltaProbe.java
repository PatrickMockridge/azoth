// Measures whether `PhaseBWRSEos` moved between the b40bb11 pin and the
// 0e34f48 commit that carries the CSP fix. `eos.bwrs_phase` publishes `h_res`,
// `s_res` and `cp_res`, which the fix rewrote, so its three states are printed
// again here and compared with the old `cubic_phase_breadth_probe.tsv` block.
//
//     javac -proc:none -cp neqsim-0e34f48.jar BwrsPinDeltaProbe.java
//     java -cp .:neqsim-0e34f48.jar BwrsPinDeltaProbe > captures/bwrs_pin_delta_probe.tsv

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseBWRSEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemBWRSEos;
import neqsim.thermo.system.SystemInterface;

public final class BwrsPinDeltaProbe {

  private BwrsPinDeltaProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-44s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-44s %s%n", label, value);
  }

  private static void forced(SystemInterface system, PhaseType type) {
    system.setNumberOfPhases(1);
    system.setMaxNumberOfPhases(1);
    system.setForcePhaseTypes(true);
    system.init(0);
    system.setPhaseType(0, type);
    system.init(3);
  }

  private static void state(String label, SystemInterface system, PhaseType type) {
    System.out.println("=== " + label);
    forced(system, type);
    PhaseInterface p = system.getPhase(0);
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
    row("enthalpy_J_per_mol", p.getEnthalpy());
    row("entropy_J_per_molK", p.getEntropy());
    row("cp_J_per_molK", p.getCp());
    row("cv_J_per_molK", p.getCv());
    if (p instanceof PhaseBWRSEos bwrs) {
      row("bwrs_F", bwrs.getF());
      row("bwrs_dFdT", bwrs.dFdT());
      row("bwrs_dFdV", bwrs.dFdV());
      row("bwrs_dFdVdV", bwrs.dFdVdV());
      row("bwrs_Fexp", bwrs.getFexp());
      row("bwrs_FexpdT", bwrs.getFexpdT());
      row("bwrs_FexpdV", bwrs.getFexpdV());
    }
    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      ComponentInterface c = p.getComponent(i);
      row("comp." + i + ".name", c.getComponentName());
      row("comp." + i + ".x", c.getx());
      row("comp." + i + ".ln_phi", c.getLogFugacityCoefficient());
    }
    System.out.println();
  }

  public static void main(String[] args) throws Exception {
    SystemInterface mixture = new SystemBWRSEos(300.0, 10.0);
    mixture.addComponent("methane", 0.5);
    mixture.addComponent("ethane", 0.5);
    mixture.setMixingRule(2);
    state("bwrs_methane_ethane_300K_10bar_gas", mixture, PhaseType.GAS);

    SystemInterface pure = new SystemBWRSEos(300.0, 10.0);
    pure.addComponent("methane", 1.0);
    pure.setMixingRule(2);
    state("bwrs_methane_300K_10bar_gas", pure, PhaseType.GAS);

    SystemInterface liquid = new SystemBWRSEos(150.0, 50.0);
    liquid.addComponent("methane", 0.5);
    liquid.addComponent("ethane", 0.5);
    liquid.setMixingRule(2);
    state("bwrs_methane_ethane_150K_50bar_liquid", liquid, PhaseType.LIQUID);
  }
}

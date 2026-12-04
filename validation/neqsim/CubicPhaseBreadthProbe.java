// The oracle for `tier1.cubic_eos_breadth_phase.port`: every state variable, getter,
// volume convention, unit conversion, cap and internal scale the five carried phase classes
// touch. PhaseCSPsrkEos is measured too, but only as evidence of the upstream defect that
// blocks its port: its reference phase is constructed at T=0, its own bubble-point example
// throws TooManyIterationsException, and a TP flash leaves F, Hres, f_scale and every
// fugacity NaN. Its finite Z and molar volume are therefore not a port target.
//
// The pin is b40bb1134508faa24b07aed9a23c4d52865e5c2a (NeqSim 3.29.0). The carried classes
// are PhaseAmmoniaEos, PhaseBWRSEos, PhaseSrkPenelouxEos, PhaseTSTEos and PhaseBNS. The
// states are forced single-phase so "which phase" is not the first question; the ammonia and
// BWRS liquid states are recorded to show the root the two gas-root-only port ids do not
// claim.
//
//     javac -proc:none -cp neqsim-588eeac.jar CubicPhaseBreadthProbe.java
//     java -cp .:neqsim-588eeac.jar CubicPhaseBreadthProbe \
//       > captures/cubic_phase_breadth_probe.tsv
//
// NeqSim's `PhaseInterface.getMolarVolume()` is in internal units (1e5 x m3/mol); both the
// internal value and the SI value are printed.

import java.util.Locale;
import neqsim.thermo.component.ComponentCSPsrk;
import neqsim.thermo.component.ComponentEosInterface;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.mixingrule.EosMixingRulesInterface;
import neqsim.thermo.phase.PhaseBNS;
import neqsim.thermo.phase.PhaseCSPsrkEos;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemAmmoniaEos;
import neqsim.thermo.system.SystemBnsEos;
import neqsim.thermo.system.SystemBWRSEos;
import neqsim.thermo.system.SystemCSPsrkEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkPenelouxEos;
import neqsim.thermo.system.SystemTSTEos;

public final class CubicPhaseBreadthProbe {

  private CubicPhaseBreadthProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-42s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-42s %s%n", label, value);
  }

  private static void forced(SystemInterface system, PhaseType type) {
    system.setNumberOfPhases(1);
    system.setMaxNumberOfPhases(1);
    system.setForcePhaseTypes(true);
    system.init(0);
    system.setPhaseType(0, type);
    system.init(3);
  }

  private static void components(PhaseInterface phase) {
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface c = phase.getComponent(i);
      String prefix = "comp." + i + ".";
      row(prefix + "name", c.getComponentName());
      row(prefix + "x", c.getx());
      row(prefix + "tc_K", c.getTC());
      row(prefix + "pc_bar", c.getPC());
      row(prefix + "molar_mass_g_per_mol", c.getMolarMass());
      row(prefix + "omega", c.getAcentricFactor());
      row(prefix + "volume_correction", c.getVolumeCorrection());
      row(prefix + "fugacity_coefficient", c.getFugacityCoefficient());
      if (c instanceof ComponentEosInterface eos) {
        row(prefix + "a", eos.geta());
        row(prefix + "aT", eos.getaT());
        row(prefix + "aDiffT", eos.getaDiffT());
        row(prefix + "b", eos.getb());
        row(prefix + "Bi", eos.getBi());
        row(prefix + "Ai", eos.getAi());
      }
      if (c instanceof ComponentCSPsrk csp) {
        row(prefix + "csp_f_scale_mix_i", csp.getF_scale_mix_i());
        row(prefix + "csp_h_scale_mix_i", csp.getH_scale_mix_i());
      }
    }
  }

  private static void mixingRule(PhaseInterface phase) {
    if (!(phase instanceof PhaseEos eos)) {
      return;
    }
    EosMixingRulesInterface rule = eos.getMixingRule();
    if (rule == null) {
      row("mixing_rule", "null");
      return;
    }
    row("mixing_rule_class", rule.getClass().getSimpleName());
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      for (int j = 0; j < phase.getNumberOfComponents(); j++) {
        row("kij." + i + "." + j, rule.getBinaryInteractionParameter(i, j));
        row("t1." + i + "." + j, rule.getBinaryInteractionParameterT1(i, j));
      }
    }
  }

  private static void phase(String label, SystemInterface system, PhaseType type) {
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
    row("cp_J_per_molK", p.getCp());
    row("cv_J_per_molK", p.getCv());
    row("enthalpy_J_per_mol", p.getEnthalpy());
    row("entropy_J_per_molK", p.getEntropy());
    row("gibbs_J_per_mol", p.getGibbsEnergy());
    row("internal_energy_J_per_mol", p.getInternalEnergy());
    row("sound_speed_m_per_s", p.getSoundSpeed());
    row("isothermal_compressibility", p.getIsothermalCompressibility());
    row("joule_thomson_K_per_bar", p.getJouleThomsonCoefficient());
    row("HresTP_J_per_mol", p.getHresTP());
    row("SresTP_J_per_molK", p.getSresTP());
    row("GresTP_J_per_mol", p.getGresTP());
    row("Cpres_J_per_molK", p.getCpres());
    components(p);
    mixingRule(p);
    if (p instanceof PhaseBNS bns) {
      row("bns_molar_volume_translation_internal", bns.getMolarVolumeTranslation());
      row("bns_molar_volume_translation_m3_per_mol", bns.getMolarVolumeTranslation() * 1.0e-5);
    }
    if (p instanceof PhaseCSPsrkEos csp) {
      row("csp_f_scale_mix", csp.getF_scale_mix());
      row("csp_h_scale_mix", csp.getH_scale_mix());
      row("csp_bref", csp.getBrefBWRSPhase());
      row("csp_acref", csp.getAcrefBWRSPhase());
      row("csp_phase_F", csp.getF());
      row("csp_phase_dFdT", csp.dFdT());
      row("csp_phase_dFdTdT", csp.dFdTdT());
      row("csp_phase_dFdV", csp.dFdV());
      row("csp_phase_dFdVdV", csp.dFdVdV());
      PhaseInterface ref = csp.getRefBWRSPhase();
      row("csp_ref_class", ref.getClass().getSimpleName());
      row("csp_ref_T", ref.getTemperature());
      row("csp_ref_P", ref.getPressure());
      row("csp_ref_molar_volume_internal", ref.getMolarVolume());
      row("csp_ref_molar_volume_m3_per_mol", ref.getMolarVolume() * 1.0e-5);
      row("csp_ref_F", ((PhaseEos) ref).getF());
      row("csp_ref_dFdT", ref.dFdT());
      row("csp_ref_dFdV", ref.dFdV());
      for (int i = 0; i < p.getNumberOfComponents(); i++) {
        ComponentCSPsrk c = (ComponentCSPsrk) p.getComponent(i);
        row("csp_dFdN." + i, c.dFdN(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      }
    }
  }

  public static void main(String[] args) throws Exception {
    // Ammonia: the phase class wraps Ammonia2023; gas roots and one forced liquid root.
    PhaseInterface ammoniaGas = null;
    SystemInterface ammonia = new SystemAmmoniaEos(298.15, 10.0);
    phase("ammonia_gas_298_15K_10bar", ammonia, PhaseType.GAS);
    ammoniaGas = ammonia.getPhase(0);
    row("ammonia_gas_gibbs_minus_h_minus_Ts",
        ammoniaGas.getGibbsEnergy() - (ammoniaGas.getEnthalpy() - ammoniaGas.getTemperature() * ammoniaGas.getEntropy()));
    phase("ammonia_gas_303_15K_1_01325bar", new SystemAmmoniaEos(303.15, 1.01325), PhaseType.GAS);
    phase("ammonia_gas_293_15K_5bar", new SystemAmmoniaEos(293.15, 5.0), PhaseType.GAS);
    phase("ammonia_liquid_293_15K_10bar", new SystemAmmoniaEos(293.15, 10.0), PhaseType.LIQUID);

    // BWRS: the MBWR-32 mixture, gas roots and one forced liquid root.
    SystemInterface bwrs = new SystemBWRSEos(300.0, 10.0);
    bwrs.addComponent("methane", 0.5);
    bwrs.addComponent("ethane", 0.5);
    bwrs.setMixingRule(2);
    phase("bwrs_methane_ethane_300K_10bar_gas", bwrs, PhaseType.GAS);

    SystemInterface bwrsPure = new SystemBWRSEos(300.0, 10.0);
    bwrsPure.addComponent("methane", 1.0);
    bwrsPure.setMixingRule(2);
    phase("bwrs_methane_300K_10bar_gas", bwrsPure, PhaseType.GAS);

    SystemInterface bwrsLiquid = new SystemBWRSEos(150.0, 50.0);
    bwrsLiquid.addComponent("methane", 0.5);
    bwrsLiquid.addComponent("ethane", 0.5);
    bwrsLiquid.setMixingRule(2);
    phase("bwrs_methane_ethane_150K_50bar_liquid", bwrsLiquid, PhaseType.LIQUID);

    // SRK Peneloux: the shift is inside b, so Z and fugacity move with it.
    for (PhaseType type : new PhaseType[] {PhaseType.GAS, PhaseType.LIQUID}) {
      SystemInterface peneloux = new SystemSrkPenelouxEos(300.0, type == PhaseType.GAS ? 50.0 : 100.0);
      peneloux.addComponent("methane", 0.7);
      peneloux.addComponent("n-butane", 0.3);
      peneloux.setMixingRule(2);
      phase("peneloux_methane_nbutane_300K_" + (type == PhaseType.GAS ? "50" : "100") + "bar_"
          + type.toString().toLowerCase(Locale.ROOT), peneloux, type);
    }

    // TST: Cubic::Tst geometry with Twu alpha; the Rackett volume correction is not read.
    for (PhaseType type : new PhaseType[] {PhaseType.GAS, PhaseType.LIQUID}) {
      SystemInterface tst = new SystemTSTEos(type == PhaseType.GAS ? 300.0 : 250.0, 50.0);
      tst.addComponent("methane", 0.5);
      tst.addComponent("ethane", 0.3);
      tst.addComponent("propane", 0.2);
      tst.setMixingRule(2);
      phase("tst_methane_ethane_propane_" + (type == PhaseType.GAS ? "300" : "250") + "K_50bar_"
          + type.toString().toLowerCase(Locale.ROOT), tst, type);
    }

    // BNS: the class's default rule is CLASSIC_T2; the explicit rule 2 state is recorded too.
    bns("bns_default_300K_100bar", 300.0, 100.0, 0.65, 0.02, 0.0, 0.01, 0.0, 0.0, false, false);
    bns("bns_default_300K_10bar", 300.0, 10.0, 0.65, 0.02, 0.0, 0.01, 0.0, 0.0, false, false);
    bns("bns_helium_300K_100bar", 300.0, 100.0, 0.65, 0.02, 0.0, 0.01, 0.0, 0.005, false, false);
    bns("bns_associated_300K_100bar", 300.0, 100.0, 0.65, 0.02, 0.0, 0.01, 0.0, 0.0, true, false);
    bns("bns_rule2_300K_100bar", 300.0, 100.0, 0.65, 0.02, 0.0, 0.01, 0.0, 0.0, false, true);

    // CSP: scaled SRK against a pure-methane BWRS reference; the reference volume is imposed.
    for (PhaseType type : new PhaseType[] {PhaseType.GAS, PhaseType.LIQUID}) {
      SystemInterface csp = new SystemCSPsrkEos(158.0, 5.662);
      csp.addComponent("nitrogen", 1.17);
      csp.addComponent("methane", 94.14);
      csp.addComponent("ethane", 5.33);
      csp.addComponent("propane", 1.1);
      csp.setMixingRule(2);
      phase("csp_n2_c1_c2_c3_158K_5_662bar_" + type.toString().toLowerCase(Locale.ROOT), csp, type);
    }
    SystemInterface cspWarm = new SystemCSPsrkEos(240.0, 50.0);
    cspWarm.addComponent("nitrogen", 1.17);
    cspWarm.addComponent("methane", 94.14);
    cspWarm.addComponent("ethane", 5.33);
    cspWarm.addComponent("propane", 1.1);
    cspWarm.setMixingRule(2);
    phase("csp_n2_c1_c2_c3_240K_50bar_gas", cspWarm, PhaseType.GAS);
  }

  private static void bns(String label, double temperature, double pressure, double sg, double yCO2, double yH2S,
      double yN2, double yH2, double yHe, boolean associated, boolean rule2) {
    SystemBnsEos system = new SystemBnsEos(temperature, pressure);
    system.setRelativeDensity(sg);
    system.setAssociatedGas(associated);
    system.setComposition(sg, yCO2, yH2S, yN2, yH2, yHe, associated);
    if (rule2) {
      system.setMixingRule(2);
    }
    phase(label, system, PhaseType.GAS);
  }
}

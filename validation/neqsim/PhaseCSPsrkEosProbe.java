// The oracle for `eos.csp_phase`: every state, scale, reference variable and
// Helmholtz derivative the fixed `PhaseCSPsrkEos` reads or publishes.
//
// The class was a port target only after equinor/neqsim#5388 was fixed by
// equinor/neqsim#5397 (merge 0e34f48d4fea4810feab5404541d7faf3f6fd8b1). At the
// earlier pin the reference was built before any temperature and a TP flash left
// F, Hres, f_scale and every ln_phi NaN; the old `CubicPhaseBreadthProbe` capture
// keeps that evidence. This probe is the fixed state, and every previously-NaN
// field is printed so the port's cases can pin it.
//
//     javac -proc:none -cp neqsim-588eeac.jar PhaseCSPsrkEosProbe.java
//     java -cp .:neqsim-588eeac.jar PhaseCSPsrkEosProbe > captures/phase_csp_srk_eos_probe.tsv
//
// NeqSim's phase molar volume and total volume are internal units (1e5 x m3/mol and
// 1e5 x m3); both the internal and SI values are printed.

import java.util.Locale;
import neqsim.thermo.component.ComponentCSPsrk;
import neqsim.thermo.component.ComponentEosInterface;
import neqsim.thermo.phase.PhaseCSPsrkEos;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseSrkEos;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemCSPsrkEos;
import neqsim.thermo.system.SystemInterface;

public final class PhaseCSPsrkEosProbe {

  private PhaseCSPsrkEosProbe() {}

  private static void row(String label, double value) {
    System.out.printf(Locale.ROOT, "%-44s %.17g%n", label, value);
  }

  private static void row(String label, String value) {
    System.out.printf(Locale.ROOT, "%-44s %s%n", label, value);
  }

  private static SystemInterface richGas(double temperature, double pressure, PhaseType type) {
    SystemInterface fluid = new SystemCSPsrkEos(temperature, pressure);
    fluid.addComponent("nitrogen", 1.17);
    fluid.addComponent("methane", 94.14);
    fluid.addComponent("ethane", 5.33);
    fluid.addComponent("propane", 1.1);
    fluid.setMixingRule(2);
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, type);
    fluid.init(3);
    return fluid;
  }

  private static SystemInterface richGasOneMole(double temperature, double pressure, PhaseType type) {
    SystemInterface fluid = new SystemCSPsrkEos(temperature, pressure);
    fluid.addComponent("nitrogen", 1.17 / 101.74);
    fluid.addComponent("methane", 94.14 / 101.74);
    fluid.addComponent("ethane", 5.33 / 101.74);
    fluid.addComponent("propane", 1.1 / 101.74);
    fluid.setMixingRule(2);
    fluid.setNumberOfPhases(1);
    fluid.setMaxNumberOfPhases(1);
    fluid.setForcePhaseTypes(true);
    fluid.init(0);
    fluid.setPhaseType(0, type);
    fluid.init(3);
    return fluid;
  }

  private static SystemInterface pureMethane(double temperature, double pressure, PhaseType type) {
    SystemInterface fluid = new SystemCSPsrkEos(temperature, pressure);
    fluid.addComponent("methane", 1.0);
    fluid.setMixingRule(2);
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
    PhaseCSPsrkEos p = (PhaseCSPsrkEos) fluid.getPhase(0);
    PhaseSrkEos ref = p.getRefBWRSPhase();

    row("class", p.getClass().getSimpleName());
    row("type", p.getType().toString());
    row("n_components", p.getNumberOfComponents());
    row("n_phase", p.getNumberOfMolesInPhase());
    row("n_total", fluid.getTotalNumberOfMoles());
    row("T_K", p.getTemperature());
    row("P_bar", p.getPressure());
    row("Z", p.getZ());
    row("density_kg_per_m3", p.getDensity());
    row("molar_volume_internal", p.getMolarVolume());
    row("molar_volume_m3_per_mol", p.getMolarVolume() * 1.0e-5);
    row("total_volume_internal", p.getTotalVolume());
    row("total_volume_m3", p.getTotalVolume() * 1.0e-5);
    row("A", p.getA());
    row("B", p.getB());
    row("f_scale_mix", p.getF_scale_mix());
    row("h_scale_mix", p.getH_scale_mix());
    row("bref_bwrs", p.getBrefBWRSPhase());
    row("acref_bwrs", p.getAcrefBWRSPhase());

    row("F", p.getF());
    row("dFdT", p.dFdT());
    row("dFdTdT", p.dFdTdT());
    row("dFdTdV", p.dFdTdV());
    row("dFdV", p.dFdV());
    row("dFdVdV", p.dFdVdV());
    row("dFdVdVdV", p.dFdVdVdV());

    row("HresTP_J_per_mol", p.getHresTP());
    row("SresTP_J_per_molK", p.getSresTP());
    row("Cpres_J_per_molK", p.getCpres());
    row("enthalpy_J_per_mol", p.getEnthalpy());
    row("entropy_J_per_molK", p.getEntropy());
    row("gibbs_J_per_mol", p.getGibbsEnergy());
    row("cp_J_per_molK", p.getCp());
    row("cv_J_per_molK", p.getCv());

    row("ref_class", ref.getClass().getSimpleName());
    row("ref_type", ref.getType().toString());
    row("ref_n_phase", ref.getNumberOfMolesInPhase());
    row("ref_T_K", ref.getTemperature());
    row("ref_P_bar", ref.getPressure());
    row("ref_Z", ref.getZ());
    row("ref_molar_volume_internal", ref.getMolarVolume());
    row("ref_molar_volume_m3_per_mol", ref.getMolarVolume() * 1.0e-5);
    row("ref_F", ((PhaseEos) ref).getF());
    row("ref_dFdT", ref.dFdT());
    row("ref_dFdTdT", ref.dFdTdT());
    row("ref_dFdTdV", ref.dFdTdV());
    row("ref_dFdV", ref.dFdV());
    row("ref_dFdVdV", ref.dFdVdV());
    row("ref_dFdVdVdV", ref.dFdVdVdV());
    row("ref_HresTP_J_per_mol", ref.getHresTP());
    row("ref_SresTP_J_per_molK", ref.getSresTP());
    row("ref_Cpres_J_per_molK", ref.getCpres());

    ComponentEosInterface methane = (ComponentEosInterface) ref.getComponent(0);
    row("ref_methane_name", ref.getComponent(0).getComponentName());
    row("ref_methane_x", ref.getComponent(0).getx());
    row("ref_methane_tc_K", ref.getComponent(0).getTC());
    row("ref_methane_pc_bar", ref.getComponent(0).getPC());
    row("ref_methane_omega", ref.getComponent(0).getAcentricFactor());
    row("ref_methane_a", methane.geta());
    row("ref_methane_aT", methane.getaT());
    row("ref_methane_aDiffT", methane.getaDiffT());
    row("ref_methane_aDiffDiffT", methane.getaDiffDiffT());
    row("ref_methane_b", methane.getb());

    for (int i = 0; i < p.getNumberOfComponents(); i++) {
      ComponentCSPsrk c = (ComponentCSPsrk) p.getComponent(i);
      String prefix = "comp." + i + ".";
      row(prefix + "name", c.getComponentName());
      row(prefix + "x", c.getx());
      row(prefix + "tc_K", c.getTC());
      row(prefix + "pc_bar", c.getPC());
      row(prefix + "molar_mass_g_per_mol", c.getMolarMass());
      row(prefix + "omega", c.getAcentricFactor());
      row(prefix + "a", c.geta());
      row(prefix + "aT", c.getaT());
      row(prefix + "aDiffT", c.getaDiffT());
      row(prefix + "b", c.getb());
      row(prefix + "Bi", c.getBi());
      row(prefix + "Ai", c.getAi());
      row(prefix + "f_scale_mix_i", c.getF_scale_mix_i());
      row(prefix + "h_scale_mix_i", c.getH_scale_mix_i());
      double psiRef = ((ComponentEosInterface) ref.getComponent(0)).getaDiffT()
          / ((ComponentEosInterface) ref.getComponent(0)).getaT() * ref.getTemperature();
      row(prefix + "Ai_over_A", c.getAi() / p.getA());
      row(prefix + "psi_ref", psiRef);
      row(prefix + "f_i_from_formula",
          (c.getAi() / p.getA() - c.getH_scale_mix_i() / p.getH_scale_mix() - psiRef)
              / (1.0 - psiRef) * p.getF_scale_mix());
      double termfi1 = c.getAi() / p.getA();
      double termfi2 = c.getH_scale_mix_i() / p.getH_scale_mix();
      double termfi3 = psiRef / p.getNumberOfMolesInPhase();
      double termfi4 = 1.0 - psiRef;
      row(prefix + "termfi1", termfi1);
      row(prefix + "termfi2", termfi2);
      row(prefix + "termfi3", termfi3);
      row(prefix + "termfi4", termfi4);
      row(prefix + "f_i_with_n",
          (termfi1 - termfi2 - termfi3) / termfi4 * p.getF_scale_mix());
      row(prefix + "ln_phi", c.getLogFugacityCoefficient());
      row(prefix + "fugacity_coefficient", c.getFugacityCoefficient());
      row(prefix + "dFdN", c.dFdN(p, p.getNumberOfComponents(), p.getTemperature(), p.getPressure()));
      PhaseSrkEos referencePhase = c.getRefPhaseBWRS().getRefBWRSPhase();
      double fScale = c.getRefPhaseBWRS().getF_scale_mix();
      double hScale = c.getRefPhaseBWRS().getH_scale_mix();
      double nPhase = c.getRefPhaseBWRS().getNumberOfMolesInPhase();
      double nRef = referencePhase.getNumberOfMolesInPhase();
      double term1 = c.getF_scale_mix_i() * ((PhaseEos) referencePhase).getF() / nRef
          * referencePhase.getTemperature() / c.getRefPhaseBWRS().getTemperature();
      double term2 = fScale
          * (referencePhase.dFdT() / nRef * (1.0 / nPhase - c.getF_scale_mix_i() / fScale)
              * referencePhase.getTemperature()
              + referencePhase.dFdV() / nRef
                  * (-1.0 * c.getH_scale_mix_i() / hScale * referencePhase.getMolarVolume()))
          * referencePhase.getTemperature() / c.getRefPhaseBWRS().getTemperature() / nRef;
      double term3 = fScale * ((PhaseEos) referencePhase).getF() / c.getRefPhaseBWRS().getTemperature()
          / nRef * (1.0 / nPhase - c.getF_scale_mix_i() / fScale) * referencePhase.getTemperature();
      row(prefix + "term1", term1);
      row(prefix + "term2", term2);
      row(prefix + "term3", term3);
      row(prefix + "phase_n", nPhase);
      row(prefix + "ref_n", nRef);
      row(prefix + "f_scale", fScale);
      row(prefix + "h_scale", hScale);
      row(prefix + "diff_1n_minus_fi_f", 1.0 / nPhase - c.getF_scale_mix_i() / fScale);
      row(prefix + "ref_dFdT", referencePhase.dFdT());
      row(prefix + "ref_dFdV", referencePhase.dFdV());
      row(prefix + "ref_V_internal", referencePhase.getMolarVolume());
      row(prefix + "fv_term", referencePhase.dFdV() * (-1.0 * c.getH_scale_mix_i() / hScale
          * referencePhase.getMolarVolume()));
    }
    System.out.println();
  }

  public static void main(String[] args) throws Exception {
    state("rich_gas_240K_50bar_gas", richGas(240.0, 50.0, PhaseType.GAS));
    state("rich_gas_158K_5_662bar_gas", richGas(158.0, 5.662, PhaseType.GAS));
    state("rich_gas_one_mole_240K_50bar_gas", richGasOneMole(240.0, 50.0, PhaseType.GAS));
    state("rich_gas_240K_50bar_liquid", richGas(240.0, 50.0, PhaseType.LIQUID));
    state("pure_methane_240K_50bar_gas", pureMethane(240.0, 50.0, PhaseType.GAS));
    state("pure_methane_150K_50bar_liquid", pureMethane(150.0, 50.0, PhaseType.LIQUID));
  }
}

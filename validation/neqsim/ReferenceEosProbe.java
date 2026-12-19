import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemEOSCGEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSpanWagnerEos;
import neqsim.thermo.system.SystemVegaEos;
import neqsim.thermo.util.Vega.NeqSimVega;
import neqsim.thermo.util.referenceequations.methaneBWR32;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.PHflashVega;
import neqsim.thermodynamicoperations.flashops.PSFlashVega;
import neqsim.thermodynamicoperations.flashops.TPflash;
import neqsim.thermodynamicoperations.flashops.VUflashPureEOSCG;

/**
 * Captures the reference-EOS system/phase wrappers and their flashes at the pin.
 */
public final class ReferenceEosProbe {
  private static final double T_REF = 298.0;

  private ReferenceEosProbe() {}

  public static void main(String[] args) {
    System.out.println("# Span-Wagner");
    spanWagner("co2_gas_300k_10bar", 300.0, 10.0, PhaseType.GAS);
    spanWagner("co2_gas_250k_5bar", 250.0, 5.0, PhaseType.GAS);
    spanWagner("co2_liquid_250k_50bar", 250.0, 50.0, PhaseType.LIQUID);
    spanWagner("co2_gas_250k_50bar", 250.0, 50.0, PhaseType.GAS);
    spanWagner("co2_supercritical_320k_80bar", 320.0, 80.0, PhaseType.LIQUID);

    System.out.println("# Vega");
    vega("he_gas_300k_10bar", 300.0, 10.0, PhaseType.GAS);
    vega("he_gas_4k_1bar", 4.0, 1.0, PhaseType.GAS);
    vega("he_liquid_4k_1bar", 4.0, 1.0, PhaseType.LIQUID);
    vega("he_liquid_4k_5bar", 4.0, 5.0, PhaseType.LIQUID);
    vega("he_supercritical_6k_10bar", 6.0, 10.0, PhaseType.LIQUID);

    System.out.println("# EOS-CG");
    eosCg("eoscg_co2_n2_gas", 300.0, 10.0, new String[] {"CO2", "nitrogen"}, new double[] {0.9, 0.1});
    eosCg("eoscg_co2_n2_dense", 250.0, 50.0, new String[] {"CO2", "nitrogen"}, new double[] {0.9, 0.1});

    System.out.println("# BWR32");
    bwr32("methane_298k_1bar", 298.0, 1.0);
    bwr32("methane_90_15k_1bar", 90.15, 1.0);
    bwr32("methane_150k_50bar", 150.0, 50.0);

    System.out.println("# Vega PH");
    vegaFlash("he_ph_gas", 298.0, 50.0, 10.0, true, 0.0);
    vegaFlash("he_ph_gas_plus100", 298.0, 50.0, 10.0, true, 100.0);
    vegaFlash("he_ph_liquid", 4.0, 4.0, 1.0, true, 0.0);

    System.out.println("# Vega PS");
    vegaFlash("he_ps_gas", 298.0, 10.0, 20.0, false, 0.0);
    vegaFlash("he_ps_liquid", 4.0, 4.0, 1.0, false, 0.0);

    System.out.println("# Vega two-phase");
    vegaTwoPhaseSearch();

    System.out.println("# EOS-CG VU");
    vuSearch();
    vuSinglePhase("co2_vu_single_294k_125bar", 294.25, 125.4);
    vuTwoPhase("co2_vu_two_phase_52bar_025", 52.0, 0.25);
    vuTwoPhase("co2_vu_two_phase_10bar_050", 10.0, 0.50);
  }

  private static void row(String key, double value) {
    System.out.println(key + "\t" + String.format(Locale.ROOT, "%.17g", value));
  }

  private static void text(String key, String value) {
    System.out.println(key + "\t" + value);
  }

  private static void spanWagner(String id, double tK, double pBar, PhaseType pt) {
    try {
      SystemSpanWagnerEos system = new SystemSpanWagnerEos(tK, pBar, false);
      system.init(0);
      PhaseInterface phase = system.getPhase(0);
      phase.setTemperature(tK);
      phase.setPressure(pBar);
      phase.init(1.0, 1, 2, pt, 1.0);
      reportSpanWagner(id, tK, pBar, pt, phase);
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static void reportSpanWagner(String id, double tK, double pBar, PhaseType pt,
      PhaseInterface phase) {
    row(id + ".T_input", tK);
    row(id + ".P_input_bar", pBar);
    text(id + ".requested_type", String.valueOf(pt));
    text(id + ".phase_type", String.valueOf(phase.getType()));
    row(id + ".z", phase.getZ());
    row(id + ".density_kg_m3", phase.getDensity());
    row(id + ".molar_density_mol_m3", phase.getDensity() / phase.getMolarMass());
    row(id + ".molar_volume_internal", phase.getMolarVolume());
    row(id + ".molar_volume_m3_per_mol", phase.getMolarVolume() * 1.0e-5);
    row(id + ".pressure_bar", phase.getPressure());
    row(id + ".enthalpy", phase.getEnthalpy());
    row(id + ".entropy", phase.getEntropy());
    row(id + ".internal_energy", phase.getInternalEnergy());
    row(id + ".gibbs_energy", phase.getGibbsEnergy());
    row(id + ".cp", phase.getCp());
    row(id + ".cv", phase.getCv());
    row(id + ".sound_speed", phase.getSoundSpeed());
    row(id + ".jt_k_per_bar", phase.getJouleThomsonCoefficient());
    row(id + ".dPdT_bar_per_k", phase.getdPdTVn());
    row(id + ".dPdV", phase.getdPdVTn());
    row(id + ".dPdrho", phase.getdPdrho());
    row(id + ".fugacity_coefficient", phase.getComponent(0).getFugacityCoefficient());
    row(id + ".fugcoef", phase.getComponent(0).fugcoef(phase));
    row(id + ".volume_correction", phase.getComponent(0).getVolumeCorrection());
  }

  private static void vega(String id, double tK, double pBar, PhaseType pt) {
    try {
      SystemVegaEos system = new SystemVegaEos(tK, pBar, false);
      system.init(0);
      PhaseInterface phase = system.getPhase(0);
      phase.setTemperature(tK);
      phase.setPressure(pBar);
      phase.init(1.0, 1, 2, pt, 1.0);
      reportVega(id, tK, pBar, pt, phase);
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static void reportVega(String id, double tK, double pBar, PhaseType pt,
      PhaseInterface phase) {
    row(id + ".T_input", tK);
    row(id + ".P_input_bar", pBar);
    text(id + ".requested_type", String.valueOf(pt));
    text(id + ".phase_type", String.valueOf(phase.getType()));
    row(id + ".z", phase.getZ());
    row(id + ".density_kg_m3", phase.getDensity());
    row(id + ".molar_density_mol_m3", phase.getDensity() / phase.getMolarMass());
    row(id + ".molar_volume_internal", phase.getMolarVolume());
    row(id + ".molar_volume_m3_per_mol", phase.getMolarVolume() * 1.0e-5);
    row(id + ".pressure_bar", phase.getPressure());
    row(id + ".enthalpy", phase.getEnthalpy());
    row(id + ".entropy", phase.getEntropy());
    row(id + ".internal_energy", phase.getInternalEnergy());
    row(id + ".gibbs_energy", phase.getGibbsEnergy());
    row(id + ".cp", phase.getCp());
    row(id + ".cv", phase.getCv());
    row(id + ".jt_k_per_bar", phase.getJouleThomsonCoefficient());
    row(id + ".dPdT", phase.getdPdTVn());
    row(id + ".dPdV", phase.getdPdVTn());
    row(id + ".dPdrho", phase.getdPdrho());
    double[] props = phase.getProperties_Vega();
    for (int i = 0; i < props.length; i++) {
      row(id + ".props." + i, props[i]);
    }
    row(id + ".fugacity_coefficient", phase.getComponent(0).getFugacityCoefficient());
    row(id + ".fugcoef", phase.getComponent(0).fugcoef(phase));
    row(id + ".volume_correction", phase.getComponent(0).getVolumeCorrection());
    NeqSimVega kernel = new NeqSimVega(phase);
    row(id + ".kernel_density", kernel.getDensity());
    row(id + ".kernel_pressure_kpa", kernel.getPressure());
  }

  private static void eosCg(String id, double tK, double pBar, String[] names, double[] z) {
    try {
      SystemEOSCGEos system = new SystemEOSCGEos(tK, pBar, false);
      for (int i = 0; i < names.length; i++) {
        system.addComponent(names[i], z[i]);
      }
      system.init(0);
      new TPflash(system).run();
      system.init(3);
      text(id + ".model", system.getModelName());
      row(id + ".number_of_phases", system.getNumberOfPhases());
      for (int index = 0; index < system.getNumberOfPhases(); index++) {
        PhaseInterface phase = system.getPhase(index);
        String label = id + ".phase" + index;
        text(label + ".type", String.valueOf(phase.getType()));
        row(label + ".z", phase.getZ());
        row(label + ".density_kg_m3", phase.getDensity());
        row(label + ".molar_volume_internal", phase.getMolarVolume());
        row(label + ".pressure_bar", phase.getPressure());
        row(label + ".enthalpy", phase.getEnthalpy());
        row(label + ".fugacity_coefficient", phase.getComponent(0).getFugacityCoefficient());
        row(label + ".volume_correction", phase.getComponent(0).getVolumeCorrection());
      }
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static void bwr32(String id, double tK, double pBar) {
    try {
      methaneBWR32 model = new methaneBWR32();
      double rhoGas = model.molDens(tK, pBar, true);
      double rhoLiquid = model.molDens(tK, pBar, false);
      row(id + ".gas_density_mol_per_l", rhoGas);
      row(id + ".gas_pressure", model.calcPressure(rhoGas, tK));
      row(id + ".liquid_density_mol_per_l", rhoLiquid);
      row(id + ".liquid_pressure", model.calcPressure(rhoLiquid, tK));
      row(id + ".pressure_at_0_04", model.calcPressure(0.04, tK));
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static void vegaFlash(String id, double tRef, double pRef, double pTarget,
      boolean enthalpy, double shift) {
    try {
      SystemInterface system = new SystemVegaEos(tRef, pRef, false);
      runVegaFlash(system, id, tRef, pRef, pTarget, enthalpy, shift);
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static void runVegaFlash(SystemInterface system, String id, double tRef, double pRef,
      double pTarget, boolean enthalpy, double shift) {
    system.init(0);
    new TPflash(system).run();
    system.init(3);
    PhaseInterface phase = system.getPhase(0);
    double n = phase.getNumberOfMolesInPhase();
    double[] props = phase.getProperties_Vega();
    double hSpec = props[7] * n + (enthalpy ? shift : 0.0);
    double sSpec = props[8] * n;
    text(id + ".components", "helium");
    row(id + ".T_ref", tRef);
    row(id + ".P_ref_bar", pRef);
    row(id + ".P_target_bar", pTarget);
    row(id + ".phases_ref", system.getNumberOfPhases());
    text(id + ".phase_type_ref", String.valueOf(phase.getType()));
    row(id + ".h_ref", props[7] * n);
    row(id + ".s_ref", props[8] * n);
    row(id + ".Hspec", hSpec);
    row(id + ".Sspec", sSpec);
    system.setPressure(pTarget);
    new TPflash(system).run();
    system.init(3);
    phase = system.getPhase(0);
    row(id + ".phases_target", system.getNumberOfPhases());
    text(id + ".phase_type_target", String.valueOf(phase.getType()));
    if (system.getNumberOfPhases() > 1) {
      row(id + ".early_return", 1.0);
      row(id + ".T_after", system.getTemperature());
      return;
    }
    row(id + ".early_return", 0.0);
    if (enthalpy) {
      new PHflashVega(system, hSpec).run();
    } else {
      new PSFlashVega(system, sSpec).run();
    }
    PhaseInterface finalPhase = system.getPhase(0);
    double nf = finalPhase.getNumberOfMolesInPhase();
    double[] finalProps = finalPhase.getProperties_Vega();
    row(id + ".T_final", system.getTemperature());
    row(id + ".phases_final", system.getNumberOfPhases());
    text(id + ".phase_type_final", String.valueOf(finalPhase.getType()));
    row(id + ".z_final", finalProps[1]);
    row(id + ".h_final", finalProps[7] * nf);
    row(id + ".s_final", finalProps[8] * nf);
    row(id + ".cp_final", finalProps[10] * nf);
    row(id + ".H_closure_rel", (finalProps[7] * nf - hSpec) / Math.abs(hSpec));
    row(id + ".S_closure_rel", (finalProps[8] * nf - sSpec) / Math.abs(sSpec));
  }

  private static void vuSearch() {
    double[] temperatures = {220.0, 230.0, 240.0, 250.0, 260.0, 270.0, 280.0, 290.0};
    double[] pressures = {6.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 50.0, 60.0};
    for (double t : temperatures) {
      for (double p : pressures) {
        try {
          SystemInterface system = eosCgSystem(t, p);
          new TPflash(system).run();
          system.init(3);
          if (system.getNumberOfPhases() > 1) {
            String id = "co2_two_phase_" + t + "k_" + p + "bar";
            row(id + ".phases", system.getNumberOfPhases());
            row(id + ".T", system.getTemperature());
            row(id + ".P", system.getPressure());
            for (int index = 0; index < system.getNumberOfPhases(); index++) {
              text(id + ".phase" + index + ".type", String.valueOf(system.getPhase(index).getType()));
              row(id + ".phase" + index + ".beta", system.getPhase(index).getBeta());
            }
          }
        } catch (Throwable ignored) {
          // record only the states that split
        }
      }
    }
  }

  private static void vegaTwoPhaseSearch() {
    double[] temperatures = {4.5, 4.8, 5.0, 5.1};
    double[] pressures = {0.5, 1.0, 1.5, 2.0};
    for (double t : temperatures) {
      for (double p : pressures) {
        try {
          SystemInterface system = new SystemVegaEos(t, p, false);
          system.setMultiPhaseCheck(true);
          system.init(0);
          new TPflash(system).run();
          system.init(3);
          if (system.getNumberOfPhases() > 1) {
            String id = "he_two_phase_" + t + "k_" + p + "bar";
            row(id + ".phases", system.getNumberOfPhases());
            row(id + ".T", system.getTemperature());
            row(id + ".P", system.getPressure());
            for (int index = 0; index < system.getNumberOfPhases(); index++) {
              text(id + ".phase" + index + ".type", String.valueOf(system.getPhase(index).getType()));
              row(id + ".phase" + index + ".beta", system.getPhase(index).getBeta());
            }
            return;
          }
        } catch (Throwable ignored) {
          // keep searching for a split state
        }
      }
    }
    text("he_two_phase.status", "NONE_FOUND");
  }

  private static void vuSinglePhase(String id, double tK, double pBar) {
    try {
      SystemInterface source = eosCgSystem(tK, pBar);
      new TPflash(source).run();
      source.init(3);
      double volume = source.getVolume("m3");
      double energy = source.getInternalEnergy("J");
      row(id + ".phases_source", source.getNumberOfPhases());
      row(id + ".volume_target_m3", volume);
      row(id + ".energy_target_j", energy);
      SystemInterface target = eosCgSystem(tK, pBar);
      new TPflash(target).run();
      target.init(3);
      new ThermodynamicOperations(target).VUflash(volume, energy, "m3", "J");
      target.init(3);
      reportVu(id, target, volume, energy);
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static void vuTwoPhase(String id, double pBar, double vaporFraction) {
    try {
      SystemInterface source = eosCgSystem(285.0, pBar);
      new ThermodynamicOperations(source).bubblePointTemperatureFlash();
      source.init(3);
      int gasIndex = -1;
      for (int index = 0; index < source.getNumberOfPhases(); index++) {
        if (source.getPhase(index).getType() == PhaseType.GAS) {
          gasIndex = index;
        }
      }
      if (gasIndex < 0 || source.getNumberOfPhases() < 2) {
        throw new IllegalStateException("saturation flash did not produce gas and liquid");
      }
      for (int index = 0; index < source.getNumberOfPhases(); index++) {
        source.setBeta(index, index == gasIndex ? vaporFraction : 1.0 - vaporFraction);
      }
      source.init(3);
      row(id + ".phases_source", source.getNumberOfPhases());
      for (int index = 0; index < source.getNumberOfPhases(); index++) {
        text(id + ".phase" + index + ".type", String.valueOf(source.getPhase(index).getType()));
        row(id + ".phase" + index + ".beta", source.getPhase(index).getBeta());
      }
      double volume = source.getVolume("m3");
      double energy = source.getInternalEnergy("J");
      row(id + ".volume_target_m3", volume);
      row(id + ".energy_target_j", energy);
      SystemInterface target = eosCgSystem(294.25, 125.4);
      new TPflash(target).run();
      target.init(3);
      new ThermodynamicOperations(target).VUflash(volume, energy, "m3", "J");
      target.init(3);
      reportVu(id, target, volume, energy);
    } catch (Throwable t) {
      text(id + ".status", "REFUSED");
      text(id + ".error", t.getClass().getSimpleName() + ": " + t.getMessage());
    }
  }

  private static SystemInterface eosCgSystem(double tK, double pBar) {
    SystemEOSCGEos system = new SystemEOSCGEos(tK, pBar, false);
    system.addComponent("CO2", 1.0);
    system.setMultiPhaseCheck(true);
    return system;
  }

  private static void reportVu(String id, SystemInterface system, double volume, double energy) {
    row(id + ".T_final", system.getTemperature());
    row(id + ".P_final_bar", system.getPressure());
    row(id + ".phases_final", system.getNumberOfPhases());
    double finalVolume = system.getVolume("m3");
    double finalEnergy = system.getInternalEnergy("J");
    row(id + ".volume_final_m3", finalVolume);
    row(id + ".energy_final_j", finalEnergy);
    row(id + ".volume_residual_rel",
        (finalVolume - volume) / Math.max(Math.abs(volume), 1.0e-30));
    row(id + ".energy_residual_rel",
        (finalEnergy - energy) / Math.max(Math.abs(energy), 1.0));
    for (int index = 0; index < system.getNumberOfPhases(); index++) {
      text(id + ".phase" + index + ".type", String.valueOf(system.getPhase(index).getType()));
      row(id + ".phase" + index + ".beta", system.getPhase(index).getBeta());
      row(id + ".phase" + index + ".z", system.getPhase(index).getZ());
    }
  }
}

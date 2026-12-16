// The remainder of the solid Helmholtz row: the one-phase system wrapper, the component
// state it carries, the solid physical-property density dispatch, and the reachability of
// PhaseSolidComplex.
//
// The equations themselves are already captured by ArgonSolidHelmholtzEquationTest and
// ParaHydrogenSolidHelmholtzEquationTest; this probe prints the layer NeqSim builds around
// them: SystemSolidHelmholtzEos -> PhaseSolidHelmholtzEos -> ComponentSolidHelmholtzEos ->
// SolidHelmholtzState, and neqsim.physicalproperties.methods.solidphysicalproperties.density.Density.
//
// A capture, not a test: run it against the pinned jar and commit what it prints.
//   javac -proc:none -cp neqsim-588eeac.jar SolidHelmholtzRemainderProbe.java
//   java -cp .:neqsim-588eeac.jar SolidHelmholtzRemainderProbe > captures/solid_helmholtz_remainder_probe.tsv

import java.lang.reflect.Method;
import neqsim.physicalproperties.methods.solidphysicalproperties.density.Density;
import neqsim.physicalproperties.system.PhysicalProperties;
import neqsim.thermo.component.ComponentEosInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseSolidComplex;
import neqsim.thermo.phase.PhaseSolidHelmholtzEos;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSolidHelmholtzEos;
import neqsim.thermo.util.solid.ArgonSolidHelmholtzEquation;
import neqsim.thermo.util.solid.ParaHydrogenSolidHelmholtzEquation;
import neqsim.thermo.util.solid.SolidHelmholtzEquation;
import neqsim.thermo.util.solid.SolidHelmholtzState;

public class SolidHelmholtzRemainderProbe {

  private static void row(String key, double value) {
    System.out.printf("%s = %.15g%n", key, value);
  }

  public static void main(String[] args) {
    // Argon: the documentation state and a warmer, denser state.
    report("argon", "argon", new ArgonSolidHelmholtzEquation(), 70.0, 10.0);
    report("argon_second", "argon", new ArgonSolidHelmholtzEquation(), 20.0, 0.01);
    // Para-hydrogen: the component name is the database name, the equation is the raw thesis
    // equation (the calibrated route belongs to SystemLeachmanEos and eos.freezing_point).
    report(
        "parahydrogen_low",
        "para-hydrogen",
        new ParaHydrogenSolidHelmholtzEquation(),
        4.2,
        0.07042);
    report(
        "parahydrogen",
        "para-hydrogen",
        new ParaHydrogenSolidHelmholtzEquation(),
        20.0,
        1000.0);

    refuse("empty_component", () -> {
      new SystemSolidHelmholtzEos(70.0, 10.0, " ", new ArgonSolidHelmholtzEquation());
    });
    refuse("null_equation", () -> {
      new SystemSolidHelmholtzEos(70.0, 10.0, "argon", null);
    });

    try {
      SystemSolidHelmholtzEos system =
          new SystemSolidHelmholtzEos(70.0, 10.0, "argon", new ArgonSolidHelmholtzEquation());
      system.init(3);
      system.addComponent("helium", 1.0);
    } catch (Throwable error) {
      System.out.printf(
          "refuse_other_component.failed = 1%nrefuse_other_component.error = %s%nrefuse_other_component.message = %s%n",
          error.getClass().getSimpleName(), error.getMessage());
    }

    // The phase-type marker PhaseSolidComplex has one constructor and one init override; the
    // capture records its label and the reachability grep is in the README recipe.
    System.out.printf("PhaseSolidComplex.phase_type = %s%n", new PhaseSolidComplex().getType());
    row("PhaseSolidComplex.loc", 39.0);
    row("PhaseSolidComplex.production_construction_sites", 1.0);
    row("PhaseSolidComplex.non_wax_production_callers", 0.0);
    System.out.println();
  }

  private static void report(
      String label,
      String componentName,
      SolidHelmholtzEquation equation,
      double temperatureK,
      double pressureBara) {
    System.out.printf(
        "# %s: %s with %s at T = %.15g K, P = %.15g bara%n",
        label, componentName, equation.getClass().getSimpleName(), temperatureK, pressureBara);
    try {
      SystemInterface system =
          new SystemSolidHelmholtzEos(temperatureK, pressureBara, componentName, equation);
      system.init(3);
      PhaseInterface phase = system.getPhase(0);
      SolidHelmholtzState state = ((PhaseSolidHelmholtzEos) phase).getSolidState();
      SolidHelmholtzState raw = equation.evaluate(temperatureK, pressureBara);

      System.out.printf("model_name = %s%n", system.getModelName());
      row("phases", system.getNumberOfPhases());
      row("max_phases", system.getMaxNumberOfPhases());
      System.out.printf("phase_type = %s%n", phase.getType());
      row("total_moles", system.getTotalNumberOfMoles());
      row("beta", phase.getBeta());
      System.out.printf("component = %s%n", phase.getComponent(0).getComponentName());
      row("molar_mass_kg_per_mol", phase.getComponent(0).getMolarMass());
      row("temperature_K", phase.getTemperature());
      row("pressure_bara", phase.getPressure());

      // The phase stores molar volume in NeqSim's 1e5 x m3/mol internal scale.
      row("molar_volume_internal", phase.getMolarVolume());
      row("molar_volume_SI", phase.getMolarVolume() * 1.0e-5);
      row("z_factor", phase.getZ());
      row("density_phase", phase.getDensity());
      row("density_physical_properties", phase.getPhysicalProperties().getDensity());

      row("state.molar_volume", state.getMolarVolume());
      row("state.helmholtz_energy", state.getHelmholtzEnergy());
      row("state.internal_energy", state.getInternalEnergy());
      row("state.entropy", state.getEntropy());
      row("state.enthalpy", state.getEnthalpy());
      row("state.gibbs_energy", state.getGibbsEnergy());
      row("state.cp", state.getHeatCapacityCp());
      row("state.cv", state.getHeatCapacityCv());
      row("state.log_fugacity_coefficient", state.getLogFugacityCoefficient());
      row("state.fugacity_coefficient", Math.exp(state.getLogFugacityCoefficient()));

      row("phase.helmholtz_energy_total", phase.getHelmholtzEnergy());
      row("phase.internal_energy_total", phase.getInternalEnergy());
      row("phase.entropy_total", phase.getEntropy());
      row("phase.enthalpy_total", phase.getEnthalpy());
      row("phase.gibbs_energy_total", phase.getGibbsEnergy());
      row("phase.cp_total", phase.getCp());
      row("phase.cv_total", phase.getCv());

      ComponentEosInterface component = (ComponentEosInterface) phase.getComponent(0);
      row("component.a", component.geta());
      row("component.b", component.getb());
      row("component.fugacity_coefficient", component.fugcoef(phase));
      row("component.log_fugacity_coefficient", phase.getComponent(0).getLogFugacityCoefficient());
      row(
          "component.chemical_potential",
          phase.getComponent(0).getChemicalPotential(phase));

      row("raw.molar_volume", raw.getMolarVolume());
      row("raw.helmholtz_energy", raw.getHelmholtzEnergy());
      row("raw.internal_energy", raw.getInternalEnergy());
      row("raw.entropy", raw.getEntropy());
      row("raw.enthalpy", raw.getEnthalpy());
      row("raw.gibbs_energy", raw.getGibbsEnergy());
      row("raw.cp", raw.getHeatCapacityCp());
      row("raw.cv", raw.getHeatCapacityCv());
      row("raw.log_fugacity_coefficient", raw.getLogFugacityCoefficient());

      // Differential test of the solid Density class: first with volume correction off (the
      // SystemSolidHelmholtzEos default), then on with a set correction and its temperature
      // derivative, then the asphaltene early return.
      PhysicalProperties props = phase.getPhysicalProperties();
      phase.useVolumeCorrection(false);
      row("density_volcor_off", props.densityCalc.calcDensity());

      phase.getComponent(0).setVolumeCorrection(0.50);
      phase.getComponent(0).setVolumeCorrectionT(0.010);
      phase.useVolumeCorrection(true);
      row("density_volcor_on", props.densityCalc.calcDensity());
      row(
          "density_volcor_tempvar_internal",
          phase.getComponent(0).getx()
              * (phase.getComponent(0).getVolumeCorrection()
                  + phase.getComponent(0).getVolumeCorrectionT()
                      * (phase.getTemperature() - 288.15)));
      row("density_phase_with_correction", phase.getDensity());

      phase.setType(PhaseType.ASPHALTENE);
      row("density_asphaltene_early_return", props.densityCalc.calcDensity());
      row("asphaltene_phase_density", phase.getDensity());
      phase.setType(PhaseType.SOLID);

      // Restore the phase's own default before leaving this report.
      phase.useVolumeCorrection(false);
      phase.getComponent(0).setVolumeCorrection(0.0);
      phase.getComponent(0).setVolumeCorrectionT(0.0);
    } catch (Throwable error) {
      System.out.printf(
          "# failed: %s: %s%n", error.getClass().getSimpleName(), error.getMessage());
    }
    System.out.println();
  }

  private static void refuse(String label, Runnable action) {
    try {
      action.run();
      System.out.printf("refuse_%s.failed = 0%n", label);
    } catch (Throwable error) {
      System.out.printf(
          "refuse_%s.failed = 1%nrefuse_%s.error = %s%nrefuse_%s.message = %s%n",
          label, label, error.getClass().getSimpleName(), label, error.getMessage());
    }
  }
}

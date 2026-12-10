// The three CPA water-phase boundaries, printed a layer at a time.
//
// `CpaWaterPhaseBoundaryCalculator` requires a `SystemSrkCPAstatoil` with mixing rule 10 and
// runs, on detached clones, a liquid-water gas dew point (`WaterDewPointTemperatureFlash(true)`,
// the mixed-liquid route), an ice point (`freezingPointTemperatureFlashResult` with the water
// solid check) and a hydrate formation temperature (`hydrateFormationTemperature`, which for a
// `SystemSrkCPA` selects `CPAHydrateModel` = `ComponentHydrateGF`).
//
// The states are the pin's own `CpaWaterPhaseBoundaryCalculatorTest` states, so the capture
// carries both the class's answer and the arithmetic under each boundary.
//
//   javac -proc:none -cp neqsim-588eeac.jar CpaWaterBoundaryProbe.java
//   java -cp .:neqsim-588eeac.jar CpaWaterBoundaryProbe > captures/cpa_water_boundary_probe.tsv

import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.component.ComponentSolid;
import neqsim.thermo.phase.PhaseHydrate;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkCPAstatoil;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.CpaWaterPhaseBoundaryCalculator;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.WaterPhaseBoundaryResult;
import neqsim.thermodynamicoperations.WaterPhaseBoundaryResult.BoundaryResult;
import neqsim.thermodynamicoperations.flashops.saturationops.FreezingPointResult;
import neqsim.thermodynamicoperations.flashops.saturationops.HydrateFormationTemperatureFlash;

public class CpaWaterBoundaryProbe {

  private static void row(String key, double value) {
    System.out.printf("%s = %.15g%n", key, value);
  }

  private static void text(String key, String value) {
    System.out.printf("%s = %s%n", key, String.valueOf(value));
  }

  private static void section(String name) {
    System.out.printf("%n# %s%n", name);
  }

  public static void main(String[] args) {
    section("documented gas, 50 bara");
    report("documented", gas(false, 50.0), true);

    for (boolean lean : new boolean[] {false, true}) {
      for (double pressure : new double[] {20.0, 50.0, 80.0}) {
        section((lean ? "lean" : "rich") + " gas, " + pressure + " bara");
        report((lean ? "lean" : "rich") + "@" + pressure, gas(lean, pressure), false);
      }
    }

    for (String inhibitor : new String[] {"MEG", "methanol"}) {
      for (boolean customKij : new boolean[] {true, false}) {
        section("inhibited " + inhibitor + (customKij ? ", pinned kij" : ", databank kij"));
        report("inhibited_" + inhibitor + (customKij ? "_kij" : "_databank"),
            inhibited(inhibitor, customKij), !customKij);
      }
    }

    section("pure water, 50 bara");
    report("pure_water", pureWater(), true);

    section("constructor refusals");
    refusals();

    section("the tabulated solid coefficient, water/methane at 273.15 K and 10 bara");
    solidCoefficient();
  }

  /** The pin's documented gas: propane-bearing, 100 ppmv water. */
  private static SystemInterface gas(boolean lean, double pressureBara) {
    SystemInterface fluid = new SystemSrkCPAstatoil(293.15, pressureBara);
    double dry = 0.9999;
    fluid.addComponent("methane", (lean ? 0.95 : 0.90) * dry);
    fluid.addComponent("ethane", (lean ? 0.03 : 0.08) * dry);
    if (lean) {
      fluid.addComponent("nitrogen", 0.01 * dry);
      fluid.addComponent("CO2", 0.01 * dry);
    } else {
      fluid.addComponent("propane", 0.02 * dry);
    }
    fluid.addComponent("water", 0.0001);
    fluid.setMixingRule(10);
    return fluid;
  }

  /** Oil, water and one aqueous inhibitor, on the pin's test state. */
  private static SystemInterface inhibited(String inhibitor, boolean customKij) {
    SystemInterface fluid = new SystemSrkCPAstatoil(293.15, 50.0);
    fluid.addComponent("methane", 0.70);
    fluid.addComponent("ethane", 0.05);
    fluid.addComponent("n-heptane", 0.10);
    fluid.addComponent("water", 0.10);
    fluid.addComponent(inhibitor, 0.05);
    fluid.setMixingRule(10);
    if (customKij) {
      fluid.setBinaryInteractionParameter("methane", "n-heptane", 0.02);
    }
    return fluid;
  }

  private static SystemInterface pureWater() {
    SystemInterface fluid = new SystemSrkCPAstatoil(293.15, 50.0);
    fluid.addComponent("water", 1.0);
    fluid.setMixingRule(10);
    return fluid;
  }

  private static void report(String label, SystemInterface fluid, boolean layers) {
    System.out.printf("%n# state: %s%n", label);
    try {
      SystemInterface probe = fluid.clone();
      probe.init(0);
      text("model_name", probe.getModelName());
      row("mixing_rule", probe.getMixingRule() == null ? Double.NaN : probe.getMixingRule().getValue());
      row("input_temperature_K", probe.getTemperature());
      row("input_pressure_bara", probe.getPressure());
      ComponentInterface water = probe.getPhase(0).getComponent("water");
      row("water_mole_fraction", water.getz());
      row("attractive_term_number", water.getAttractiveTermNumber());
      text("water_attractive_term", water.getAttractiveTerm().getClass().getSimpleName());
    } catch (Exception error) {
      text("state_failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }

    try {
      SystemInterface flash = fluid.clone();
      flash.setMultiPhaseCheck(true);
      new ThermodynamicOperations(flash).TPflash();
      inventory("tpflash", flash);
    } catch (Exception error) {
      text("tpflash_failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }

    try {
      fluid.init(0);
      WaterPhaseBoundaryResult result = new ThermodynamicOperations(fluid).cpaWaterPhaseBoundaryTemperatures();
      row("result.pressure_bara", result.getPressureBara());
      text("result.model", result.getModel());
      row("result.mixing_rule", result.getMixingRule());
      row("result.water_mole_fraction", result.getWaterMoleFraction());
      row("result.is_complete", result.isComplete() ? 1.0 : 0.0);
      text("result.explanation", result.getExplanation());
      boundary("liquid_water", result.getLiquidWater());
      boundary("ice", result.getIce());
      boundary("hydrate", result.getHydrate());
    } catch (Exception error) {
      text("calculator_failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }

    if (layers) {
      dewLayer(fluid);
      freezingLayer(fluid);
      hydrateLayer(fluid);
    }
    System.out.println();
  }

  private static void boundary(String name, BoundaryResult result) {
    text(name + ".status", String.valueOf(result.getStatus()));
    row(name + ".temperature_c", result.getTemperatureC());
    row(name + ".temperature_k",
        Double.isFinite(result.getTemperatureC()) ? result.getTemperatureC() + 273.15 : Double.NaN);
    row(name + ".residual", result.getResidual());
    row(name + ".water_activity", result.getWaterActivity());
    text(name + ".diagnostic", result.getDiagnostic());
    text(name + ".phase_reference", result.getPhaseReference());
  }

  private static void inventory(String prefix, SystemInterface fluid) {
    row(prefix + ".phase_count", fluid.getNumberOfPhases());
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      PhaseInterface phase = fluid.getPhase(p);
      text(prefix + ".phase[" + p + "].type", String.valueOf(phase.getType()));
      row(prefix + ".phase[" + p + "].beta", phase.getBeta());
      if (phase.hasComponent("water")) {
        row(prefix + ".phase[" + p + "].x_water", phase.getComponent("water").getx());
        row(prefix + ".phase[" + p + "].f_water", phase.getFugacity("water"));
      }
    }
  }

  private static void dewLayer(SystemInterface fluid) {
    try {
      SystemInterface trial = fluid.clone();
      trial.setMultiPhaseCheck(true);
      new ThermodynamicOperations(trial).waterDewPointTemperatureFlash(true);
      row("dew.temperature_K", trial.getTemperature());
      inventory("dew", trial);
    } catch (Exception error) {
      text("dew.failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }
  }

  private static void freezingLayer(SystemInterface fluid) {
    try {
      SystemInterface trial = fluid.clone();
      trial.setMultiPhaseCheck(true);
      trial.setSolidPhaseCheck("water");
      FreezingPointResult result = new ThermodynamicOperations(trial).freezingPointTemperatureFlashResult();
      row("freezing.temperature_K", result.getTemperature("K"));
      row("freezing.temperature_C", result.getTemperature("C"));
      row("freezing.residual", result.getResidual());
      row("freezing.converged", result.isConverged() ? 1.0 : 0.0);
      row("freezing.iterations", result.getIterations());
      text("freezing.failure", result.getFailureReason());
      inventory("freezing", trial);
      solidCoefficients("freezing", trial);
    } catch (Exception error) {
      text("freezing.failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }
  }

  private static void hydrateLayer(SystemInterface fluid) {
    try {
      text("hydrate.model", PhaseHydrate.hydrateModelFor(fluid));
      SystemInterface trial = fluid.clone();
      trial.setMultiPhaseCheck(true);
      trial.setHydrateCheck(true);
      ThermodynamicOperations operations = new ThermodynamicOperations(trial);
      operations.hydrateFormationTemperature();
      HydrateFormationTemperatureFlash flash = (HydrateFormationTemperatureFlash) operations.getOperation();
      row("hydrate.temperature_K", trial.getTemperature());
      row("hydrate.last_residual", flash.getLastResidual());
      row("hydrate.converged", flash.isConverged() ? 1.0 : 0.0);
      inventory("hydrate", trial);
    } catch (Exception error) {
      text("hydrate.failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }
  }

  private static void solidCoefficients(String prefix, SystemInterface fluid) {
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      PhaseInterface phase = fluid.getPhase(p);
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface component = phase.getComponent(i);
        if (component instanceof ComponentSolid) {
          ComponentSolid solid = (ComponentSolid) component;
          row(prefix + ".solid_phi[" + component.getName() + "]", solid.getFugacityCoefficient());
          row(prefix + ".solid_density_solid[" + component.getName() + "]",
              solid.getPureComponentSolidDensity(solid.getTriplePointTemperature()));
        }
      }
    }
  }

  private static void refusals() {
    try {
      SystemInterface dry = new SystemSrkCPAstatoil(293.15, 50.0);
      dry.addComponent("methane", 1.0);
      dry.setMixingRule(10);
      dry.init(0);
      new CpaWaterPhaseBoundaryCalculator(dry);
      text("dry", "no refusal");
    } catch (Exception error) {
      text("dry", error.getClass().getSimpleName() + ": " + error.getMessage());
    }

    try {
      SystemInterface wrongRule = gas(false, 50.0);
      wrongRule.setMixingRule("classic");
      wrongRule.init(0);
      new CpaWaterPhaseBoundaryCalculator(wrongRule);
      text("wrong_rule", "no refusal");
    } catch (Exception error) {
      text("wrong_rule", error.getClass().getSimpleName() + ": " + error.getMessage());
    }

    try {
      SystemInterface plain = new SystemSrkEos(293.15, 50.0);
      plain.addComponent("methane", 0.9999);
      plain.addComponent("water", 0.0001);
      plain.setMixingRule("classic");
      plain.init(0);
      new CpaWaterPhaseBoundaryCalculator(plain);
      text("plain_srk", "no refusal");
    } catch (Exception error) {
      text("plain_srk", error.getClass().getSimpleName() + ": " + error.getMessage());
    }
  }

  private static void solidCoefficient() {
    try {
      SystemInterface fluid = new SystemSrkEos(273.15, 10.0);
      fluid.addComponent("water", 0.5);
      fluid.addComponent("methane", 0.5);
      fluid.setMixingRule(2);
      fluid.setMultiPhaseCheck(true);
      fluid.setSolidPhaseCheck("water");
      fluid.init(0);
      fluid.init(1);
      new ThermodynamicOperations(fluid).TPflash();
      inventory("solid_example", fluid);
      solidCoefficients("solid_example", fluid);
    } catch (Exception error) {
      text("solid_example.failure", error.getClass().getSimpleName() + ": " + error.getMessage());
    }
  }
}

// The reactive flash family's remaining branches: an ionic fluid through both flash
// entry points, the entropy-specified PH mode, and the NR = 0 delegation to a conventional
// PH/PS flash.
//
//     javac -proc:none -cp neqsim-c34cfa4.jar ReactiveFamilyProbe.java
//     java -cp .:neqsim-c34cfa4.jar ReactiveFamilyProbe > captures/reactive_family_probe.tsv

import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemFurstElectrolyteEos;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.flashops.reactiveflash.FormulaMatrix;
import neqsim.thermodynamicoperations.flashops.reactiveflash.ModifiedRANDSolver;
import neqsim.thermodynamicoperations.flashops.reactiveflash.ReactiveMultiphasePHflash;
import neqsim.thermodynamicoperations.flashops.reactiveflash.ReactiveMultiphaseTPflash;

public class ReactiveFamilyProbe {

  public static void main(String[] args) {
    // The electrolyte reactive fluid the upstream state-consistency test uses: methane and
    // CO2 over a NaCl brine, with the nine species chemicalReactionInit adds.
    ionicTp("ionic-303K-14bar", 303.15, 14.0);
    // A neutral fluid at the same state, for the ionic diagnostics' zeros.
    neutralTp("neutral-303K-14bar", 303.15, 14.0);
    // The two outer-loop modes on the same ionic fluid.
    ionicPh("ionic-ph-303K-from-283K", 303.15, 283.15, 14.0, false);
    ionicPh("ionic-ps-303K-from-283K", 303.15, 283.15, 14.0, true);
    // NR = 0 with two phases: the conventional flash is delegated to, in both H and S modes.
    nrZeroPh("nr0-ph-methane-water", 300.0, 280.0, 50.0, false);
    nrZeroPh("nr0-ps-methane-water", 300.0, 280.0, 50.0, true);
    // The neutral reactive PS round trip.
    neutralReactivePs("wgs-ps-600K-from-500K", 600.0, 500.0, 1.0);
  }

  static SystemInterface buildIonic(double temperature, double pressure) {
    SystemInterface fluid = new SystemFurstElectrolyteEos(temperature, pressure);
    fluid.addComponent("methane", 7.0);
    fluid.addComponent("CO2", 0.5);
    fluid.addComponent("water", 2.3);
    fluid.addComponent("Na+", 0.1);
    fluid.addComponent("Cl-", 0.1);
    fluid.chemicalReactionInit();
    fluid.createDatabase(true);
    fluid.setMixingRule(4);
    fluid.setMultiPhaseCheck(true);
    return fluid;
  }

  static SystemInterface buildNeutral(double temperature, double pressure) {
    SystemInterface fluid = new SystemSrkEos(temperature, pressure);
    fluid.addComponent("methane", 7.0);
    fluid.addComponent("CO2", 0.5);
    fluid.addComponent("water", 2.3);
    fluid.setMixingRule("classic");
    fluid.setMultiPhaseCheck(true);
    return fluid;
  }

  static void ionicTp(String label, double temperature, double pressure) {
    System.out.println("fluid=" + label);
    System.out.println("temperature_K=" + temperature);
    System.out.println("pressure_bara=" + pressure);
    SystemInterface fluid = buildIonic(temperature, pressure);
    prepared(fluid);
    ReactiveMultiphaseTPflash flash = new ReactiveMultiphaseTPflash(fluid);
    flash.run();
    flashResult("tp", flash, fluid);
    systemState("tp", fluid);
    solver(flash);
    System.out.println();
  }

  static void neutralTp(String label, double temperature, double pressure) {
    System.out.println("fluid=" + label);
    System.out.println("temperature_K=" + temperature);
    System.out.println("pressure_bara=" + pressure);
    SystemInterface fluid = buildNeutral(temperature, pressure);
    prepared(fluid);
    ReactiveMultiphaseTPflash flash = new ReactiveMultiphaseTPflash(fluid);
    flash.run();
    flashResult("tp", flash, fluid);
    systemState("tp", fluid);
    solver(flash);
    System.out.println();
  }

  static void ionicPh(String label, double equilibriumTemperature, double perturbed,
      double pressure, boolean entropy) {
    System.out.println("fluid=" + label);
    System.out.println("mode=" + (entropy ? "ps" : "ph"));
    System.out.println("equilibrium_temperature_K=" + equilibriumTemperature);
    System.out.println("perturbed_temperature_K=" + perturbed);
    System.out.println("pressure_bara=" + pressure);

    SystemInterface fluid = buildIonic(equilibriumTemperature, pressure);
    ReactiveMultiphaseTPflash tp = new ReactiveMultiphaseTPflash(fluid);
    tp.run();
    fluid.init(2);
    double target = entropy ? fluid.getEntropy() : fluid.getEnthalpy();
    System.out.println("tp_converged=" + tp.isConverged());
    System.out.println("tp_target=" + target);
    System.out.println("tp_phases=" + fluid.getNumberOfPhases());

    fluid.setTemperature(perturbed);
    ReactiveMultiphasePHflash flash = entropy
        ? new ReactiveMultiphasePHflash(fluid, 0.0)
        : new ReactiveMultiphasePHflash(fluid, target);
    if (entropy) {
      flash.setEntropySpec(target);
    }
    flash.run();
    fluid.init(2);
    System.out.println("converged=" + flash.isConverged());
    System.out.println("equilibrium_temperature_K=" + flash.getEquilibriumTemperature());
    System.out.println("outer_iterations=" + flash.getOuterIterations());
    System.out.println("total_inner_iterations=" + flash.getTotalInnerIterations());
    System.out.println("final_enthalpy_J=" + fluid.getEnthalpy());
    System.out.println("final_entropy_J_per_K=" + fluid.getEntropy());
    printPhPrivate(flash);
    System.out.println("final_phases=" + fluid.getNumberOfPhases());
    printPhases(fluid);
    System.out.println();
  }

  static void nrZeroPh(String label, double equilibriumTemperature, double perturbed,
      double pressure, boolean entropy) {
    System.out.println("fluid=" + label);
    System.out.println("mode=" + (entropy ? "ps" : "ph"));
    System.out.println("equilibrium_temperature_K=" + equilibriumTemperature);
    System.out.println("perturbed_temperature_K=" + perturbed);
    System.out.println("pressure_bara=" + pressure);

    SystemInterface fluid = new SystemSrkEos(equilibriumTemperature, pressure);
    fluid.addComponent("methane", 0.5);
    fluid.addComponent("water", 0.5);
    fluid.setMixingRule("classic");
    fluid.setMultiPhaseCheck(true);
    ReactiveMultiphaseTPflash tp = new ReactiveMultiphaseTPflash(fluid);
    tp.run();
    fluid.init(2);
    double target = entropy ? fluid.getEntropy() : fluid.getEnthalpy();
    System.out.println("tp_converged=" + tp.isConverged());
    System.out.println("tp_equilibrium_total_moles=" + tp.getEquilibriumTotalMoles());
    System.out.println("tp_target=" + target);
    System.out.println("tp_phases=" + fluid.getNumberOfPhases());

    fluid.setTemperature(perturbed);
    ReactiveMultiphasePHflash flash = entropy
        ? new ReactiveMultiphasePHflash(fluid, 0.0)
        : new ReactiveMultiphasePHflash(fluid, target);
    if (entropy) {
      flash.setEntropySpec(target);
    }
    flash.run();
    fluid.init(2);
    System.out.println("converged=" + flash.isConverged());
    System.out.println("equilibrium_temperature_K=" + flash.getEquilibriumTemperature());
    System.out.println("outer_iterations=" + flash.getOuterIterations());
    System.out.println("total_inner_iterations=" + flash.getTotalInnerIterations());
    System.out.println("final_enthalpy_J=" + fluid.getEnthalpy());
    System.out.println("final_entropy_J_per_K=" + fluid.getEntropy());
    printPhPrivate(flash);
    System.out.println("final_phases=" + fluid.getNumberOfPhases());
    printPhases(fluid);
    System.out.println();
  }

  static void neutralReactivePs(String label, double equilibriumTemperature, double perturbed,
      double pressure) {
    System.out.println("fluid=" + label);
    System.out.println("mode=ps");
    System.out.println("equilibrium_temperature_K=" + equilibriumTemperature);
    System.out.println("perturbed_temperature_K=" + perturbed);
    System.out.println("pressure_bara=" + pressure);

    SystemInterface fluid = new SystemSrkEos(equilibriumTemperature, pressure);
    String[] names = { "CO", "water", "CO2", "hydrogen" };
    double[] amounts = { 0.25, 0.25, 0.25, 0.25 };
    for (int i = 0; i < names.length; i++) {
      fluid.addComponent(names[i], amounts[i]);
    }
    fluid.setMixingRule("classic");
    ReactiveMultiphaseTPflash tp = new ReactiveMultiphaseTPflash(fluid);
    tp.run();
    fluid.init(2);
    double entropy = fluid.getEntropy();
    System.out.println("tp_converged=" + tp.isConverged());
    System.out.println("tp_target=" + entropy);
    fluid.setTemperature(perturbed);
    ReactiveMultiphasePHflash flash = new ReactiveMultiphasePHflash(fluid, 0.0);
    flash.setEntropySpec(entropy);
    flash.run();
    fluid.init(2);
    System.out.println("converged=" + flash.isConverged());
    System.out.println("equilibrium_temperature_K=" + flash.getEquilibriumTemperature());
    System.out.println("outer_iterations=" + flash.getOuterIterations());
    System.out.println("total_inner_iterations=" + flash.getTotalInnerIterations());
    System.out.println("final_entropy_J_per_K=" + fluid.getEntropy());
    printPhPrivate(flash);
    printPhases(fluid);
    System.out.println();
  }

  static void prepared(SystemInterface fluid) {
    System.out.println("system_class=" + fluid.getClass().getName());
    FormulaMatrix matrix = new FormulaMatrix(fluid);
    System.out.println("n_elements=" + matrix.getNumberOfElements());
    System.out.println("rank=" + matrix.getRank());
    System.out.println("independent_reactions=" + matrix.getNumberOfIndependentReactions());
    System.out.println("has_ionic_species=" + matrix.hasIonicSpecies());
    double[] charges = matrix.getIonicCharges();
    System.out.println("n_components=" + fluid.getNumberOfComponents());
    for (int i = 0; i < fluid.getNumberOfComponents(); i++) {
      ComponentInterface component = fluid.getPhase(0).getComponent(i);
      System.out.println("component[" + i + "].name=" + component.getName());
      System.out.println("component[" + i + "].charge=" + charges[i]);
      System.out.println("component[" + i + "].moles=" + component.getNumberOfmoles());
      System.out.println("component[" + i + "].z=" + component.getz());
    }
  }

  static void flashResult(String prefix, ReactiveMultiphaseTPflash flash,
      SystemInterface fluid) {
    System.out.println(prefix + "_converged=" + flash.isConverged());
    System.out.println(prefix + "_iterations=" + flash.getTotalIterations());
    System.out.println(prefix + "_residual=" + flash.getFinalResidual());
    System.out.println(prefix + "_element_residual=" + flash.getFinalElementResidual());
    System.out.println(prefix + "_equilibrium_total_moles=" + flash.getEquilibriumTotalMoles());
    System.out.println(prefix + "_gibbs=" + flash.getFinalGibbsEnergy());
    System.out.println(prefix + "_number_of_reactions=" + flash.getNumberOfReactions());
  }

  static void systemState(String prefix, SystemInterface fluid) {
    fluid.init(2);
    System.out.println(prefix + "_phases=" + fluid.getNumberOfPhases());
    System.out.println(prefix + "_temperature_K=" + fluid.getTemperature());
    System.out.println(prefix + "_pressure_bara=" + fluid.getPressure());
    System.out.println(prefix + "_total_moles=" + fluid.getTotalNumberOfMoles());
    System.out.println(prefix + "_enthalpy_J=" + fluid.getEnthalpy());
    System.out.println(prefix + "_entropy_J_per_K=" + fluid.getEntropy());
    printPhases(fluid);
  }

  static void printPhases(SystemInterface fluid) {
    for (int p = 0; p < fluid.getNumberOfPhases(); p++) {
      PhaseInterface phase = fluid.getPhase(p);
      String prefix = "phase[" + p + "]";
      System.out.println(prefix + ".type=" + phase.getType());
      System.out.println(prefix + ".beta=" + fluid.getBeta(p));
      System.out.println(prefix + ".z=" + phase.getZ());
      System.out.println(prefix + ".moles=" + phase.getNumberOfMolesInPhase());
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        ComponentInterface component = phase.getComponent(i);
        String cprefix = prefix + ".component[" + i + "]";
        System.out.println(cprefix + ".name=" + component.getName());
        System.out.println(cprefix + ".x=" + component.getx());
        System.out.println(cprefix + ".moles=" + component.getNumberOfMolesInPhase());
        System.out.println(cprefix + ".ln_phi=" + component.getLogFugacityCoefficient());
      }
    }
  }

  static void solver(ReactiveMultiphaseTPflash flash) {
    try {
      ModifiedRANDSolver solver = (ModifiedRANDSolver) field(flash, "solver");
      if (solver == null) {
        System.out.println("solver=null");
        return;
      }
      System.out.println("solver_iterations=" + solver.getIterationsUsed());
      System.out.println("solver_residual=" + solver.getFinalResidual());
      System.out.println("solver_element_residual=" + solver.getFinalElementResidual());
      System.out.println("solver_is_electrolyte_eos=" + solver.isElectrolyteEOS());
      double[] reference = solver.getLnPhiRef();
      double[] g0 = solver.getG0();
      boolean[] isIon = (boolean[]) field(solver, "isIon");
      boolean[] isGas = (boolean[]) field(solver, "isGasPhase");
      for (int i = 0; i < g0.length; i++) {
        System.out.println("solver.g0[" + i + "]=" + g0[i]);
        System.out.println("solver.ln_phi_ref[" + i + "]=" + reference[i]);
        System.out.println("solver.is_ion[" + i + "]=" + isIon[i]);
      }
      if (isGas != null) {
        for (int p = 0; p < isGas.length; p++) {
          System.out.println("solver.is_gas_phase[" + p + "]=" + isGas[p]);
        }
      }
    } catch (ReflectiveOperationException ex) {
      System.out.println("solver_read_failed=" + ex);
    }
  }

  static void printPhPrivate(ReactiveMultiphasePHflash flash) {
    try {
      java.lang.reflect.Field spec = flash.getClass().getDeclaredField("thermochemicalEnthalpySpec");
      spec.setAccessible(true);
      System.out.println("thermochemical_enthalpy_spec_J=" + spec.get(flash));
      java.lang.reflect.Method inventory = flash.getClass().getDeclaredMethod("getFormationEnthalpyInventory", boolean.class);
      inventory.setAccessible(true);
      System.out.println("formation_enthalpy_inventory_J=" + inventory.invoke(flash, true));
    } catch (ReflectiveOperationException ex) {
      System.out.println("ph_private_read_failed=" + ex);
    }
  }

  static Object field(Object target, String name) throws ReflectiveOperationException {
    java.lang.reflect.Field f = target.getClass().getDeclaredField(name);
    f.setAccessible(true);
    return f.get(target);
  }
}

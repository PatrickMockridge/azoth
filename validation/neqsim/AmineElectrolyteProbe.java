// `AmineSystem`'s electrolyte-CPA flash contracts at pin 588eeac.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineElectrolyteProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineElectrolyteProbe > captures/amine_electrolyte_probe.tsv
//
// The probe records the reaction rows `chemicalReactionInit` enables, the initial component
// slate and phases, the state after `runTPflash`, every phase getter the flash and pH paths
// read, the reaction residuals left by the flash, and the bubble-point flash's starting and
// final states. Outcomes are values or `REFUSED`; nothing is inferred from a method name.

import java.util.ArrayList;
import java.util.Locale;
import java.util.Map;
import neqsim.chemicalreactions.ChemicalReactionOperations;
import neqsim.chemicalreactions.chemicalreaction.ChemicalReaction;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseEos;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.util.amines.AmineSystem;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class AmineElectrolyteProbe {
  private interface Call {
    double evaluate() throws Exception;
  }

  private static void number(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (Throwable error) {
      refuse(key, error);
    }
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value == null ? "" : value.replace('\n', ' '));
  }

  private static void bool(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void refuse(String key, Throwable error) {
    System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s: %s%n", key, error.getClass().getName(),
        String.valueOf(error.getMessage()).replace('\n', ' '));
  }

  private static AmineSystem amine(String id, AmineSystem.AmineType type, double t, double p,
      double concentration, double loading) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    AmineSystem amine = new AmineSystem(type, t, p);
    amine.setAmineConcentration(concentration);
    amine.setCO2Loading(loading);
    return amine;
  }

  private static void printArray(String key, double[] values) {
    StringBuilder out = new StringBuilder(key).append('\t');
    for (int i = 0; i < values.length; i++) {
      if (i > 0) {
        out.append(' ');
      }
      out.append(String.format(Locale.ROOT, "%.17g", values[i]));
    }
    System.out.println(out);
  }

  private static void printStrings(String key, String[] values) {
    System.out.println(key + "\t" + String.join("|", values));
  }

  private static void dumpReactionRows(String id, SystemInterface system) {
    ChemicalReactionOperations ops = system.getChemicalReactionOperations();
    ArrayList<ChemicalReaction> rows = ops.getReactionList().getChemicalReactionList();
    number(id + ".reaction_count", () -> rows.size());
    for (int i = 0; i < rows.size(); i++) {
      ChemicalReaction reaction = rows.get(i);
      String prefix = id + ".reaction." + i;
      text(prefix + ".name", reaction.getName());
      text(prefix + ".reference", reaction.getReference());
      text(prefix + ".validation_status", String.valueOf(reaction.getValidationStatus()));
      printStrings(prefix + ".names", reaction.getNames());
      printArray(prefix + ".stoich", reaction.getStocCoefs());
      printStrings(prefix + ".reactants", reaction.getReactantNames());
      printStrings(prefix + ".products", reaction.getProductNames());
      printArray(prefix + ".k_coefficients", reaction.getEquilibriumConstantCoefficients());
      number(prefix + ".reference_temperature", reaction::getReferenceTemperature);
      number(prefix + ".rate_factor", reaction::getRateFactor);
      number(prefix + ".activation_energy", reaction::getActivationEnergy);
      number(prefix + ".k_at_313_15", () -> reaction.getK(system.getPhase(0)));
      number(prefix + ".ln_k_at_313_15", () -> Math.log(reaction.getK(system.getPhase(0))));
    }
  }

  private static void dumpPhase(String id, String stage, SystemInterface system, int phase) {
    PhaseInterface held = system.getPhase(phase);
    String prefix = id + "." + stage + ".phase." + phase;
    text(prefix + ".class", held.getClass().getName());
    text(prefix + ".type", held.getPhaseTypeName());
    number(prefix + ".beta", held::getBeta);
    number(prefix + ".moles", held::getNumberOfMolesInPhase);
    number(prefix + ".temperature", held::getTemperature);
    number(prefix + ".pressure", held::getPressure);
    number(prefix + ".molar_mass", held::getMolarMass);
    number(prefix + ".molar_volume", held::getMolarVolume);
    number(prefix + ".density", held::getDensity);
    number(prefix + ".z_factor", held::getZ);
    number(prefix + ".enthalpy_J", held::getEnthalpy);
    number(prefix + ".enthalpy_J_per_mol", () -> held.getEnthalpy("J/mol"));
    number(prefix + ".entropy_J_per_K", held::getEntropy);
    number(prefix + ".entropy_J_per_molK", () -> held.getEntropy("J/molK"));
    number(prefix + ".gibbs_energy_J", held::getGibbsEnergy);
    number(prefix + ".internal_energy_J", held::getInternalEnergy);
    number(prefix + ".cp_J_per_K", held::getCp);
    number(prefix + ".cv_J_per_K", held::getCv);
    if (held instanceof PhaseEos) {
      PhaseEos eos = (PhaseEos) held;
      number(prefix + ".ares_tv", eos::getAresTV);
      number(prefix + ".sres_tv", eos::getSresTV);
      number(prefix + ".sres_tp", eos::getSresTP);
      number(prefix + ".hres_tp", eos::getHresTP);
    }
    int count = held.getNumberOfComponents();
    for (int i = 0; i < count; i++) {
      ComponentInterface component = held.getComponent(i);
      String cp = prefix + ".component." + i;
      text(cp + ".name", component.getName());
      number(cp + ".x", component::getx);
      number(cp + ".z", component::getz);
      number(cp + ".moles_in_phase", component::getNumberOfMolesInPhase);
      number(cp + ".moles_total", component::getNumberOfmoles);
      number(cp + ".ionic_charge", component::getIonicCharge);
      number(cp + ".log_fugacity_coefficient", component::getLogFugacityCoefficient);
      number(cp + ".fugacity_coefficient", component::getFugacityCoefficient);
    }
    number(prefix + ".ph_activity", () -> held.getpH());
    number(prefix + ".ph_activity_method", () -> held.getpH("activity"));
    number(prefix + ".ph_molarity", () -> held.getpH("molarity"));
    number(prefix + ".ph_molality", () -> held.getpH("molality"));
    number(prefix + ".ph_acidgas", () -> held.getpH("acidgas"));
    int h3o = -1;
    int water = -1;
    for (int i = 0; i < count; i++) {
      String name = held.getComponent(i).getName();
      if ("H3O+".equals(name)) {
        h3o = i;
      } else if ("water".equals(name)) {
        water = i;
      }
    }
    if (h3o >= 0 && water >= 0) {
      final int h = h3o;
      final int w = water;
      number(prefix + ".gamma_h3o_water", () -> held.getActivityCoefficient(h, w));
      number(prefix + ".h3o_activity_mole_fraction",
          () -> held.getComponent(h).getx() * held.getActivityCoefficient(h, w));
    }
  }

  private static void dumpSystem(String id, String stage, SystemInterface system) {
    String prefix = id + "." + stage;
    number(prefix + ".phase_count", system::getNumberOfPhases);
    number(prefix + ".max_phase_count", system::getMaxNumberOfPhases);
    bool(prefix + ".chemical_system", system.isChemicalSystem());
    text(prefix + ".mixing_rule", system.getMixingRuleName());
    text(prefix + ".reaction_data_source",
        String.valueOf(system.getChemicalReactionDataSource()));
    text(prefix + ".reaction_basis",
        String.valueOf(system.getChemicalReactionConcentrationBasis()));
    number(prefix + ".temperature", system::getTemperature);
    number(prefix + ".pressure", system::getPressure);
    number(prefix + ".total_moles", system::getTotalNumberOfMoles);
    text(prefix + ".model_name", system.getModelName());
    for (int phase = 0; phase < system.getNumberOfPhases(); phase++) {
      dumpPhase(id, stage, system, phase);
    }
    try {
      ChemicalReactionOperations ops = system.getChemicalReactionOperations();
      if (ops != null) {
        Map<String, Double> residuals = ops.getReactionLogResiduals();
        number(prefix + ".reaction_residual_count", residuals::size);
        for (Map.Entry<String, Double> entry : residuals.entrySet()) {
          final double value = entry.getValue();
          System.out.printf(Locale.ROOT, "%s.reaction_residual.%s\t%.17g%n", prefix,
              entry.getKey(), value);
        }
        number(prefix + ".max_reaction_log_residual",
            ops::getMaximumAbsoluteReactionLogResidual);
        number(prefix + ".reactive_phase_charge_moles",
            ops::getReactivePhaseChargeMoles);
        number(prefix + ".max_element_balance_residual",
            ops::getMaximumAbsoluteElementBalanceResidual);
        number(prefix + ".delta_reaction_heat", ops::getDeltaReactionHeat);
      }
    } catch (Throwable error) {
      refuse(prefix + ".reaction_state", error);
    }
  }

  private static void flashScenario(String id, AmineSystem.AmineType type, double t, double p,
      double concentration, double loading) {
    AmineSystem amine = amine(id, type, t, p, concentration, loading);
    SystemInterface system;
    try {
      system = amine.createSystem();
    } catch (Throwable error) {
      refuse(id + ".create_system", error);
      return;
    }
    dumpSystem(id, "created", system);
    dumpReactionRows(id, system);

    // `createSystem` has not run a flash; record the state before and after `runTPflash`.
    dumpSystem(id, "before_flash", system);
    try {
      system = amine.runTPflash();
      dumpSystem(id, "after_tpflash", system);
      number(id + ".getter.phase_count", () -> amine.getSystem().getNumberOfPhases());
      number(id + ".getter.pH", amine::getpH);
      number(id + ".getter.co2_partial_pressure", amine::getCO2PartialPressure);
      number(id + ".getter.rigorous_co2_partial_pressure",
          amine::getCO2PartialPressureRigorous);
      number(id + ".getter.bubble_point_pressure", amine::calcBubblePointPressure);
    } catch (Throwable error) {
      refuse(id + ".flash_accessors", error);
    }
    System.out.println();
  }

  private static void bubbleScenario(String id, AmineSystem.AmineType type, double t, double p,
      double concentration, double loading) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    AmineSystem amine = new AmineSystem(type, t, p);
    amine.setAmineConcentration(concentration);
    amine.setCO2Loading(loading);
    try {
      SystemInterface system = amine.createSystem();
      dumpSystem(id, "before_bubble", system);
      ThermodynamicOperations ops = new ThermodynamicOperations(system);
      ops.bubblePointPressureFlash(false);
      number(id + ".bubble.pressure", system::getPressure);
      number(id + ".bubble.phase_count", system::getNumberOfPhases);
      number(id + ".bubble.co2_partial_pressure_rigorous",
          () -> system.getPhase(0).getComponent("CO2").getx() * system.getPressure());
      dumpSystem(id, "after_bubble", system);
    } catch (Throwable error) {
      refuse(id + ".bubble", error);
    }
    try {
      // The public wrapper on an unflashed fluid, and the rigorous accessor on its own
      // unflashed fluid; both mutate the system they create.
      AmineSystem wrapperBubble = new AmineSystem(type, t, p);
      wrapperBubble.setAmineConcentration(concentration);
      wrapperBubble.setCO2Loading(loading);
      number(id + ".wrapper_bubble.pressure", wrapperBubble::calcBubblePointPressure);
      dumpSystem(id, "after_wrapper_bubble", wrapperBubble.getSystem());
    } catch (Throwable error) {
      refuse(id + ".wrapper_bubble", error);
    }
    try {
      AmineSystem unflashedRigorous = new AmineSystem(type, t, p);
      unflashedRigorous.setAmineConcentration(concentration);
      unflashedRigorous.setCO2Loading(loading);
      number(id + ".unflashed_rigorous.accessor",
          unflashedRigorous::getCO2PartialPressureRigorous);
      dumpSystem(id, "after_unflashed_rigorous", unflashedRigorous.getSystem());
    } catch (Throwable error) {
      refuse(id + ".unflashed_rigorous", error);
    }
    try {
      // A fresh fluid is used here because the bubble-point call above mutates its system.
      AmineSystem fresh = new AmineSystem(type, t, p);
      fresh.setAmineConcentration(concentration);
      fresh.setCO2Loading(loading);
      fresh.runTPflash();
      dumpSystem(id, "after_flash_before_rigorous", fresh.getSystem());
      number(id + ".rigorous.accessor", fresh::getCO2PartialPressureRigorous);
      dumpSystem(id, "after_rigorous", fresh.getSystem());
    } catch (Throwable error) {
      refuse(id + ".rigorous", error);
    }
    System.out.println();
  }

  private static void directState(String id, String[] names, double[] moles, double t, double p,
      int mixingRule) {
    System.out.printf(Locale.ROOT, "# %s%n", id);
    try {
      // The exact raw slate, built directly rather than through `AmineSystem.createSystem`.
      SystemInterface system = new neqsim.thermo.system.SystemElectrolyteCPAstatoil(t, p);
      for (int i = 0; i < names.length; i++) {
        system.addComponent(names[i], moles[i]);
      }
      system.createDatabase(true);
      system.chemicalReactionInit();
      system.setMixingRule(mixingRule);
      system.init(0);
      dumpSystem(id, "direct_created", system);
      new ThermodynamicOperations(system).TPflash();
      system.initProperties();
      dumpSystem(id, "direct_flashed", system);
    } catch (Throwable error) {
      refuse(id + ".direct", error);
    }
    System.out.println();
  }

  public static void main(String[] args) {
    // The supported closed chemistry: MDEA + CO2 + water, with the MDEASystem slate.
    flashScenario("flash_mdea_50wt_l0.4_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.50,
        0.40);
    flashScenario("flash_mdea_50wt_l0.2_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.50,
        0.20);
    flashScenario("flash_mdea_30wt_l0.1_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.30,
        0.10);
    flashScenario("flash_mdea_50wt_l0.0_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.50,
        0.00);

    // The non-supported amine slates are evidence, not closed-chemistry port rows.
    flashScenario("flash_mea_30wt_l0.4_313K_1bar", AmineSystem.AmineType.MEA, 313.15, 1.01325, 0.30,
        0.40);

    // Bubble-point states, each on a fresh system.
    bubbleScenario("bubble_mdea_50wt_l0.4_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.50,
        0.40);
    bubbleScenario("bubble_mdea_50wt_l0.2_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.50,
        0.20);
    bubbleScenario("bubble_mdea_30wt_l0.1_313K_1bar", AmineSystem.AmineType.MDEA, 313.15, 1.01325, 0.30,
        0.10);
    bubbleScenario("bubble_mdea_50wt_l0.4_353K_10bar", AmineSystem.AmineType.MDEA, 353.15, 10.0, 0.50,
        0.40);

    // The exact raw slate, for comparison with the AmineSystem builder.
    directState("direct_mdea_water_co2", new String[] { "MDEA", "water", "CO2", "H3O+", "OH-",
        "HCO3-", "CO3--", "MDEA+" }, new double[] { 0.13132859486057957, 0.8686714051394204,
        0.05253143794423183, 1.0e-20, 1.0e-20, 1.0e-20, 1.0e-20, 1.0e-20 }, 313.15, 1.01325,
        10);
  }
}

// The coupled MDEA/CO2/water electrolyte flash at the pinned NeqSim chemistry.
//
//     cd validation/neqsim
//     ../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar CoupledAmineFlashProbe.java
//     ../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar CoupledAmineFlashProbe > captures/coupled_amine_flash_probe.tsv
//
// The pinned jar's `AmineSystem.runTPflash` leaves the final chemical pass out of phase
// equilibrium (issue #5950). This probe applies the coupled inventory refinement of PR #5951
// (`ReactiveAmineFlash.solve` and `TPflash.refineIonicGasAqueousEndpoint`, commit
// 2644bcddcbd9a3d5dfcffd940852284c13bf617e) using the pinned jar's own phase and chemistry
// arithmetic: the ionic Rachford-Rice projection alternates with `solveChemEq(1,1)` and the
// bounded vector extrapolation until both the phase and reaction gates pass. It records the
// feed amounts and the returned phase, composition, enthalpy, pH and residual state.

import java.util.Locale;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.util.amines.AmineSystem;

public class CoupledAmineFlashProbe {
  private static final int MAX_COUPLED_STEPS = 200;
  private static final int INNER_PHASE_STEPS = 100;
  private static final double INNER_PHASE_TOLERANCE = 1.0e-12;
  private static final double PHASE_FRACTION_FLOOR = 1.0e-12;
  private static final double K_FLOOR = 1.0e-50;
  private static final double K_CEILING = 1.0e50;
  private static final double REACTION_TOLERANCE = 2.0e-6;
  private static final double CHARGE_TOLERANCE = 1.0e-10;

  private static void number(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void text(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value == null ? "" : value.replace('\n', ' '));
  }

  private static boolean isIon(ComponentInterface component) {
    return component.getIonicCharge() != 0.0 || component.isIsIon();
  }

  private static double rachfordRice(SystemInterface system, double beta, double[] k) {
    double residual = 0.0;
    for (int i = 0; i < k.length; i++) {
      double z = system.getPhase(0).getComponent(i).getz();
      double difference = k[i] - 1.0;
      residual += z * difference / (1.0 + beta * difference);
    }
    return residual;
  }

  private static double solveBeta(SystemInterface system, double[] k) {
    double low = PHASE_FRACTION_FLOOR;
    double high = 1.0 - PHASE_FRACTION_FLOOR;
    double rLow = rachfordRice(system, low, k);
    double rHigh = rachfordRice(system, high, k);
    if (!Double.isFinite(rLow) || !Double.isFinite(rHigh) || rLow <= 0.0 || rHigh >= 0.0) {
      return Double.NaN;
    }
    for (int step = 0; step < INNER_PHASE_STEPS; step++) {
      double middle = 0.5 * (low + high);
      double residual = rachfordRice(system, middle, k);
      if (residual > 0.0) {
        low = middle;
      } else {
        high = middle;
      }
    }
    return 0.5 * (low + high);
  }

  private static boolean project(SystemInterface system) {
    int gasPhase = system.getPhaseNumberOfPhase(PhaseType.GAS);
    int aqueousPhase = system.getPhaseNumberOfPhase(PhaseType.AQUEOUS);
    if (gasPhase < 0 || aqueousPhase < 0 || gasPhase == aqueousPhase
        || system.getNumberOfPhases() != 2) {
      return false;
    }
    int count = system.getPhase(0).getNumberOfComponents();
    double[] k = new double[count];
    boolean converged = false;
    for (int iteration = 0; iteration < INNER_PHASE_STEPS; iteration++) {
      try {
        system.init(1);
      } catch (Exception error) {
        return false;
      }
      for (int i = 0; i < count; i++) {
        ComponentInterface component = system.getPhase(0).getComponent(i);
        if (isIon(component)) {
          k[i] = 0.0;
          continue;
        }
        double gasPhi = system.getPhase(gasPhase).getComponent(i).getFugacityCoefficient();
        double aqueousPhi =
            system.getPhase(aqueousPhase).getComponent(i).getFugacityCoefficient();
        if (!(gasPhi > 0.0) || !(aqueousPhi > 0.0) || !Double.isFinite(gasPhi)
            || !Double.isFinite(aqueousPhi)) {
          return false;
        }
        k[i] = Math.max(K_FLOOR, Math.min(K_CEILING, aqueousPhi / gasPhi));
      }
      double beta = solveBeta(system, k);
      if (!Double.isFinite(beta)) {
        return false;
      }
      double maxChange = Math.abs(beta - system.getBeta(gasPhase));
      system.setBeta(gasPhase, beta);
      system.setBeta(aqueousPhase, 1.0 - beta);
      for (int i = 0; i < count; i++) {
        double z = system.getPhase(0).getComponent(i).getz();
        double denominator = 1.0 + beta * (k[i] - 1.0);
        if (!(denominator > 0.0) || !Double.isFinite(denominator)) {
          return false;
        }
        double xAqueous = z / denominator;
        double xGas = k[i] * xAqueous;
        maxChange = Math.max(maxChange,
            Math.abs(xAqueous - system.getPhase(aqueousPhase).getComponent(i).getx()));
        maxChange = Math.max(maxChange,
            Math.abs(xGas - system.getPhase(gasPhase).getComponent(i).getx()));
        system.getPhase(aqueousPhase).getComponent(i).setx(xAqueous);
        system.getPhase(gasPhase).getComponent(i).setx(xGas);
      }
      if (maxChange < INNER_PHASE_TOLERANCE) {
        converged = true;
        break;
      }
    }
    if (!converged) {
      return false;
    }
    try {
      system.init(1);
    } catch (Exception error) {
      return false;
    }
    return true;
  }

  private static double extrapolationFactor(double[] previous, double[] delta) {
    double dot = 0.0;
    double norm = 0.0;
    for (int i = 0; i < delta.length; i++) {
      dot += delta[i] * previous[i];
      norm += previous[i] * previous[i];
    }
    return dot > 0.0 && dot < norm ? Math.min(12.0, norm / (norm - dot)) : 1.0;
  }

  private static int solveCoupled(SystemInterface system) {
    PhaseInterface gas = system.getPhase(0);
    PhaseInterface aqueous = system.getPhase(1);
    if (gas.getType() != PhaseType.GAS || aqueous.getType() != PhaseType.AQUEOUS) {
      throw new IllegalStateException("expected gas phase 0 and aqueous phase 1");
    }
    int count = gas.getNumberOfComponents();
    double[] previous = new double[count];
    double[] delta = new double[count];
    for (int step = 0; step < MAX_COUPLED_STEPS; step++) {
      if (!project(system)) {
        throw new IllegalStateException("phase projection failed");
      }
      if (system.getChemicalReactionOperations().getMaximumAbsoluteReactionLogResidual()
              <= REACTION_TOLERANCE
          && Math.abs(system.getChemicalReactionOperations().getReactivePhaseChargeMoles())
              <= CHARGE_TOLERANCE) {
        return step;
      }
      if (!system.getChemicalReactionOperations().solveChemEq(1, 1)) {
        throw new IllegalStateException("aqueous speciation failed");
      }
      for (int i = 0; i < count; i++) {
        delta[i] = gas.getComponent(i).getNumberOfMolesInPhase()
            + aqueous.getComponent(i).getNumberOfMolesInPhase()
            - gas.getComponent(i).getNumberOfmoles();
      }
      double factor = step % 4 == 3 ? extrapolationFactor(previous, delta) : 1.0;
      for (int i = 0; i < count; i++) {
        if (gas.getComponent(i).getNumberOfmoles() + factor * delta[i] <= 0.0) {
          factor = 1.0;
          break;
        }
      }
      double total = 0.0;
      for (int i = 0; i < count; i++) {
        double amount = gas.getComponent(i).getNumberOfmoles() + factor * delta[i];
        gas.getComponent(i).setNumberOfmoles(amount);
        aqueous.getComponent(i).setNumberOfmoles(amount);
        total += amount;
      }
      system.setTotalNumberOfMolesRaw(total);
      for (int i = 0; i < count; i++) {
        double fraction = gas.getComponent(i).getNumberOfmoles() / total;
        gas.getComponent(i).setz(fraction);
        aqueous.getComponent(i).setz(fraction);
      }
      system.initBeta();
      system.normalizeBeta();
      System.arraycopy(delta, 0, previous, 0, count);
    }
    throw new IllegalStateException("coupled flash did not converge");
  }

  private static void dumpFeed(String id, SystemInterface system) {
    number(id + ".feed.T", system.getTemperature());
    number(id + ".feed.P_bara", system.getPressure());
    number(id + ".feed.component_count", system.getPhase(0).getNumberOfComponents());
    double total = 0.0;
    int count = system.getPhase(0).getNumberOfComponents();
    for (int i = 0; i < count; i++) {
      total += system.getPhase(0).getComponent(i).getNumberOfmoles();
    }
    number(id + ".feed.total_moles", total);
    for (int i = 0; i < count; i++) {
      ComponentInterface component = system.getPhase(0).getComponent(i);
      String prefix = id + ".feed.component." + i;
      text(prefix + ".name", component.getName());
      number(prefix + ".moles", component.getNumberOfmoles());
      number(prefix + ".z", component.getNumberOfmoles() / total);
    }
  }

  private static double phaseLogFugacityResidual(SystemInterface system) {
    int count = system.getPhase(0).getNumberOfComponents();
    double worst = 0.0;
    for (int i = 0; i < count; i++) {
      ComponentInterface gas = system.getPhase(0).getComponent(i);
      ComponentInterface aqueous = system.getPhase(1).getComponent(i);
      if (isIon(gas) || gas.getx() <= 1.0e-30 || aqueous.getx() <= 1.0e-30) {
        continue;
      }
      double ratio = gas.getx() * gas.getFugacityCoefficient()
          / (aqueous.getx() * aqueous.getFugacityCoefficient());
      if (ratio > 0.0 && Double.isFinite(ratio)) {
        worst = Math.max(worst, Math.abs(Math.log(ratio)));
      }
    }
    return worst;
  }

  private static void dumpState(String id, SystemInterface system, int iterations) {
    try {
      system.init(2);
    } catch (Exception error) {
      System.out.println(id + ".init2_error\t" + error.getMessage());
    }
    int count = system.getPhase(0).getNumberOfComponents();
    number(id + ".phase_count", system.getNumberOfPhases());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      text(id + ".phase_type." + p, phase.getPhaseTypeName());
      number(id + ".phase_fraction." + p, phase.getBeta());
      number(id + ".phase_moles_total." + p, phase.getNumberOfMolesInPhase());
      for (int i = 0; i < count; i++) {
        ComponentInterface component = phase.getComponent(i);
        number(id + ".phase_moles." + p + "." + i, component.getNumberOfMolesInPhase());
        number(id + ".phase_composition." + p + "." + i, component.getx());
      }
      number(id + ".phase_enthalpy_J_per_mol." + p,
          phase.getEnthalpy("J/mol"));
    }
    double totalMoles = 0.0;
    double totalEnthalpy = 0.0;
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      double moles = system.getPhase(p).getNumberOfMolesInPhase();
      totalMoles += moles;
      totalEnthalpy += moles * system.getPhase(p).getEnthalpy("J/mol");
    }
    number(id + ".molar_enthalpy_J_per_mol", totalEnthalpy / totalMoles);
    number(id + ".vapour_fraction",
        system.getNumberOfPhases() == 2 ? system.getPhase(0).getBeta() : 0.0);
    PhaseInterface aqueous = system.getPhase(system.getNumberOfPhases() - 1);
    number(id + ".aqueous_ph", aqueous.getpH());
    for (int i = 0; i < count; i++) {
      if ("CO2".equals(system.getPhase(0).getComponent(i).getName())) {
        number(id + ".co2_partial_pressure_Pa",
            system.getPhase(0).getComponent(i).getx() * system.getPressure() * 1.0e5);
      }
    }
    number(id + ".max_log_fugacity_residual", phaseLogFugacityResidual(system));
    number(id + ".max_reaction_log_residual",
        system.getChemicalReactionOperations().getMaximumAbsoluteReactionLogResidual());
    number(id + ".max_element_residual_mol",
        system.getChemicalReactionOperations().getMaximumAbsoluteElementBalanceResidual());
    number(id + ".max_charge_moles",
        Math.abs(system.getChemicalReactionOperations().getReactivePhaseChargeMoles()));
    number(id + ".iterations", iterations);
  }

  private static void scenario(String id, double concentration, double loading) {
    System.out.println("# " + id);
    AmineSystem amine = new AmineSystem(AmineSystem.AmineType.MDEA, 313.15, 1.01325);
    amine.setAmineConcentration(concentration);
    amine.setCO2Loading(loading);
    try {
      SystemInterface feed = amine.createSystem();
      dumpFeed(id, feed);
      SystemInterface system = amine.runTPflash();
      int count = system.getPhase(0).getNumberOfComponents();
      double[] amounts = new double[count];
      double total = 0.0;
      for (int i = 0; i < count; i++) {
        double amount = 0.0;
        for (int phase = 0; phase < system.getNumberOfPhases(); phase++) {
          amount += system.getPhase(phase).getComponent(i).getNumberOfMolesInPhase();
        }
        amounts[i] = amount;
        total += amount;
      }
      for (int i = 0; i < count; i++) {
        for (int phase = 0; phase < system.getNumberOfPhases(); phase++) {
          ComponentInterface component = system.getPhase(phase).getComponent(i);
          component.setNumberOfmoles(amounts[i]);
          component.setz(amounts[i] / total);
        }
      }
      system.setTotalNumberOfMolesRaw(total);
      int iterations = solveCoupled(system);
      dumpState(id, system, iterations);
    } catch (Throwable error) {
      System.out.println(id + ".refused\t" + error.getClass().getName() + ": "
          + error.getMessage());
    }
    System.out.println();
  }

  public static void main(String[] args) {
    scenario("mdea_50wt_l0.4_313K_1bar", 0.50, 0.40);
    scenario("mdea_50wt_l0.2_313K_1bar", 0.50, 0.20);
    scenario("mdea_30wt_l0.1_313K_1bar", 0.30, 0.10);
  }
}

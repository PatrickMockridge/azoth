package neqsim.thermodynamicoperations.flashops;

import java.util.Locale;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.phase.PhaseType;
import neqsim.thermo.system.SystemElectrolyteCPAstatoil;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSeawater;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

/**
 * The flash-breadth row at NeqSim `0e34f48`.
 *
 * <p>
 * One probe for the whole row: `PHflashSingleComp`/`PSflashSingleComp` on PR and SRK,
 * `SeawaterPHflash`, `IonicAqueousPhaseEquilibrium` (package-private, hence this package),
 * `VHflashQfunc`, the `VUflash` dispatcher, and the six already-ported classes at their
 * case states. Every state is printed as `key value` at full precision, with totals and
 * molar values beside each other so the amount basis is visible.
 *
 * <pre>
 * javac -proc:none -cp neqsim-588eeac.jar -d . FlashBreadthProbe.java
 * java -cp .:neqsim-588eeac.jar neqsim.thermodynamicoperations.flashops.FlashBreadthProbe
 * </pre>
 */
public final class FlashBreadthProbe {

  private FlashBreadthProbe() {}

  private static void section(String name) {
    System.out.printf("%n=== %s%n", name);
  }

  private static void kv(String key, double value) {
    System.out.printf(Locale.ROOT, "%-48s %.17g%n", key, value);
  }

  private static void txt(String key, String value) {
    System.out.printf("%-48s %s%n", key, value);
  }

  private static SystemInterface pure(String eos, String name, double t, double pbar) {
    SystemInterface system = eos.equals("srk") ? new SystemSrkEos(t, pbar) : new SystemPrEos(t, pbar);
    system.addComponent(name, 1.0);
    system.setMixingRule("classic");
    if (eos.equals("pr")) {
      system.setAttractiveTerm(1);
    }
    return system;
  }

  private static SystemInterface binary(double t, double pbar) {
    SystemInterface system = new SystemPrEos(t, pbar);
    system.addComponent("methane", 0.6);
    system.addComponent("n-butane", 0.4);
    system.setMixingRule("classic");
    system.setAttractiveTerm(1);
    return system;
  }

  private static void printSystem(String tag, SystemInterface system) {
    system.init(3);
    txt(tag + ".model", system.getModelName());
    kv(tag + ".n_total", system.getTotalNumberOfMoles());
    kv(tag + ".T_K", system.getTemperature());
    kv(tag + ".P_bar", system.getPressure());
    kv(tag + ".phases", system.getNumberOfPhases());
    kv(tag + ".V_m3_total", system.getVolume());
    kv(tag + ".H_total_J", system.getEnthalpy());
    kv(tag + ".H_molar_J_per_mol", system.getEnthalpy("J/mol"));
    kv(tag + ".S_total_J_per_K", system.getEntropy());
    kv(tag + ".S_molar_J_per_molK", system.getEntropy("J/molK"));
    kv(tag + ".U_total_J", system.getInternalEnergy());
    kv(tag + ".Cp_total_J_per_K", system.getCp());
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface phase = system.getPhase(p);
      txt(tag + ".phase" + p + ".type", String.valueOf(phase.getType()));
      txt(tag + ".phase" + p + ".class", phase.getClass().getSimpleName());
      kv(tag + ".phase" + p + ".beta", system.getBeta(p));
      kv(tag + ".phase" + p + ".moles", phase.getNumberOfMolesInPhase());
      kv(tag + ".phase" + p + ".Z", phase.getZ());
      kv(tag + ".phase" + p + ".V_molar", phase.getMolarVolume());
      for (int i = 0; i < phase.getNumberOfComponents(); i++) {
        txt(tag + ".phase" + p + ".comp" + i, phase.getComponent(i).getComponentName());
        kv(tag + ".phase" + p + ".x" + i, phase.getComponent(i).getx());
      }
    }
  }

  private static void phSingle(String eos, String name, double t, double pbar) {
    section("ph_single_" + eos + "_" + name + "_" + (int) t + "K_" + (int) pbar + "bar");
    SystemInterface base = pure(eos, name, t, pbar);
    new ThermodynamicOperations(base).TPflash();
    base.init(3);
    double pc = base.getPhase(0).getComponent(0).getPC();
    kv("pc_bar", pc);
    kv("T0_K", base.getTemperature());
    kv("P_bar", base.getPressure());
    if (base.getPressure() < pc) {
      SystemInterface sat = base.clone();
      ThermodynamicOperations ops = new ThermodynamicOperations(sat);
      ops.TPflash();
      try {
        if (sat.getPhase(0).getType() == PhaseType.GAS) {
          ops.dewPointTemperatureFlash();
        } else {
          ops.bubblePointTemperatureFlash();
        }
      } catch (Exception ex) {
        txt("saturation_error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
        return;
      }
      sat.init(3);
      kv("Tsat_K", sat.getTemperature());
      double gasH = sat.getPhase(0).getEnthalpy("J/mol") * sat.getTotalNumberOfMoles();
      double liqH = sat.getPhase(1).getEnthalpy("J/mol") * sat.getTotalNumberOfMoles();
      kv("H_gas_total_J", gasH);
      kv("H_liq_total_J", liqH);
      double[] targets = {0.5 * (liqH + gasH), liqH - 0.05 * (gasH - liqH),
          gasH + 0.05 * (gasH - liqH)};
      for (int i = 0; i < targets.length; i++) {
        SystemInterface trial = pure(eos, name, t, pbar);
        new ThermodynamicOperations(trial).TPflash();
        txt("target" + i + ".kind", i == 0 ? "inside_span" : (i == 1 ? "below_span" : "above_span"));
        kv("target" + i + ".H_total_J", targets[i]);
        try {
          new PHflashSingleComp(trial, targets[i], 0).run();
          printSystem("target" + i, trial);
        } catch (Exception ex) {
          txt("target" + i + ".error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
        }
      }
    } else {
      SystemInterface trial = pure(eos, name, t, pbar);
      new ThermodynamicOperations(trial).TPflash();
      trial.init(3);
      double h = trial.getEnthalpy();
      kv("H_total_J", h);
      try {
        new PHflashSingleComp(trial, h, 0).run();
        printSystem("above_pc", trial);
      } catch (Exception ex) {
        txt("above_pc.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      }
    }
  }

  private static void psSingle(String eos, String name, double t, double pbar) {
    section("ps_single_" + eos + "_" + name + "_" + (int) t + "K_" + (int) pbar + "bar");
    SystemInterface base = pure(eos, name, t, pbar);
    new ThermodynamicOperations(base).TPflash();
    base.init(3);
    double pc = base.getPhase(0).getComponent(0).getPC();
    kv("pc_bar", pc);
    kv("T0_K", base.getTemperature());
    kv("P_bar", base.getPressure());
    if (base.getPressure() < pc) {
      SystemInterface sat = base.clone();
      ThermodynamicOperations ops = new ThermodynamicOperations(sat);
      ops.TPflash();
      try {
        if (sat.getPhase(0).getType() == PhaseType.GAS) {
          ops.dewPointTemperatureFlash();
        } else {
          ops.bubblePointTemperatureFlash();
        }
      } catch (Exception ex) {
        txt("saturation_error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
        return;
      }
      sat.init(3);
      kv("Tsat_K", sat.getTemperature());
      double gasS = sat.getPhase(0).getEntropy() / sat.getPhase(0).getNumberOfMolesInPhase()
          * sat.getTotalNumberOfMoles();
      double liqS = sat.getPhase(1).getEntropy() / sat.getPhase(1).getNumberOfMolesInPhase()
          * sat.getTotalNumberOfMoles();
      kv("S_gas_total_J_per_K", gasS);
      kv("S_liq_total_J_per_K", liqS);
      double[] targets = {0.5 * (liqS + gasS), liqS - 0.05 * (gasS - liqS),
          gasS + 0.05 * (gasS - liqS)};
      for (int i = 0; i < targets.length; i++) {
        SystemInterface trial = pure(eos, name, t, pbar);
        new ThermodynamicOperations(trial).TPflash();
        txt("target" + i + ".kind", i == 0 ? "inside_span" : (i == 1 ? "below_span" : "above_span"));
        kv("target" + i + ".S_total_J_per_K", targets[i]);
        try {
          new PSflashSingleComp(trial, targets[i], 0).run();
          printSystem("target" + i, trial);
        } catch (Exception ex) {
          txt("target" + i + ".error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
        }
      }
      // The class's own validateInput is reachable directly.
      SystemInterface bad = pure(eos, name, t, pbar);
      try {
        new PSflashSingleComp(bad, Double.NaN, 0).run();
        txt("nan_target", "no error");
      } catch (Exception ex) {
        txt("nan_target", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      }
    } else {
      SystemInterface trial = pure(eos, name, t, pbar);
      new ThermodynamicOperations(trial).TPflash();
      trial.init(3);
      double s = trial.getEntropy();
      kv("S_total_J_per_K", s);
      try {
        new PSflashSingleComp(trial, s, 0).run();
        printSystem("above_pc", trial);
      } catch (Exception ex) {
        txt("above_pc.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      }
    }
  }

  private static void seawater() {
    section("seawater_ph");
    SystemSeawater base = new SystemSeawater(298.15, 10.0, 35.16504);
    new ThermodynamicOperations(base).TPflash();
    base.init(3);
    kv("salinity_g_per_kg", base.getSalinity());
    SystemSeawater low = base.clone();
    low.setTemperature(273.15);
    new ThermodynamicOperations(low).TPflash();
    low.init(3);
    SystemSeawater high = base.clone();
    high.setTemperature(353.0);
    new ThermodynamicOperations(high).TPflash();
    high.init(3);
    double hLow = low.getEnthalpy();
    double hHigh = high.getEnthalpy();
    kv("H_273.15_total_J", hLow);
    kv("Cp_273.15_total_J_per_K", low.getCp());
    kv("H_353_total_J", hHigh);
    kv("Cp_353_total_J_per_K", high.getCp());
    double[] targets = {hLow, 0.5 * (hLow + hHigh), hHigh, hLow - 1.0, hHigh + 1.0, Double.NaN};
    for (int i = 0; i < targets.length; i++) {
      txt("target" + i + ".kind", i == 5 ? "nan" : "enthalpy");
      kv("target" + i + ".H_total_J", targets[i]);
      SystemSeawater trial = base.clone();
      try {
        new SeawaterPHflash(trial, targets[i]).run();
        printSystem("target" + i, trial);
      } catch (Exception ex) {
        txt("target" + i + ".error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
      }
    }
    SystemSeawater empty = base.clone();
    empty.setTotalNumberOfMoles(0.0);
    try {
      new SeawaterPHflash(empty, 0.0).run();
      txt("empty_zero", "returned without error");
    } catch (Exception ex) {
      txt("empty_zero", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
    try {
      new SeawaterPHflash(empty, 1.0).run();
      txt("empty_nonzero", "returned without error");
    } catch (Exception ex) {
      txt("empty_nonzero", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
  }

  private static SystemInterface electrolyte(double t, double pbar, String[] names, double[] moles) {
    SystemInterface system = new SystemElectrolyteCPAstatoil(t, pbar);
    for (int i = 0; i < names.length; i++) {
      system.addComponent(names[i], moles[i]);
    }
    system.setMixingRule(10);
    system.setMultiPhaseCheck(true);
    return system;
  }

  private static void ionic(String label, SystemInterface feed) {
    section("ionic_" + label);
    txt("isApplicable_ionic", String.valueOf(IonicAqueousPhaseEquilibrium.isApplicable(feed)));
    txt("isApplicable_co2brine", String.valueOf(CO2BrinePhaseEquilibrium.isApplicable(feed)));
    txt("isIonicAqueousRootSearchApplicable",
        String.valueOf(CO2BrinePhaseEquilibrium.isIonicAqueousRootSearchApplicable(feed)));
    SystemInterface candidate = feed.clone();
    try {
      new IonicAqueousPhaseEquilibrium(candidate).run();
      printSystem("ionic", candidate);
    } catch (Exception ex) {
      txt("ionic.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
    SystemInterface shared = feed.clone();
    try {
      CO2BrinePhaseEquilibrium search = new CO2BrinePhaseEquilibrium(shared);
      search.runIonicAqueousRootSearch();
      txt("shared.accepted_root", String.valueOf(search.getAcceptedRoot()));
      kv("shared.min_trial_distance", search.getMinimumTrialDistance());
      printSystem("shared", shared);
    } catch (Exception ex) {
      txt("shared.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
  }

  private static void vhQfunc() {
    section("vh_qfunc_main");
    SystemInterface base = new SystemSrkEos(273.15 + 55.0, 50.0);
    base.addComponent("methane", 31.0);
    base.addComponent("ethane", 4.0);
    base.addComponent("n-heptane", 0.2);
    base.setMixingRule("classic");
    new ThermodynamicOperations(base).TPflash();
    base.init(3);
    double vMain = base.getVolume() * 0.9;
    double hMain = base.getEnthalpy() * 1.1;
    kv("main.Vspec_m3", vMain);
    kv("main.Hspec_total_J", hMain);
    try {
      SystemInterface trial = new SystemSrkEos(273.15 + 55.0, 50.0);
      trial.addComponent("methane", 31.0);
      trial.addComponent("ethane", 4.0);
      trial.addComponent("n-heptane", 0.2);
      trial.setMixingRule("classic");
      new VHflashQfunc(trial, vMain, hMain).run();
      printSystem("main", trial);
    } catch (Exception ex) {
      txt("main.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("vh_qfunc_case_state");
    SystemInterface state = binary(330.0, 25.0);
    new ThermodynamicOperations(state).TPflash();
    state.init(3);
    double v = state.getVolume();
    double h = state.getEnthalpy();
    kv("case.Vspec_m3", v);
    kv("case.Hspec_total_J", h);
    try {
      SystemInterface trial = binary(300.0, 12.5);
      new VHflashQfunc(trial, v, h).run();
      printSystem("case", trial);
    } catch (Exception ex) {
      txt("case.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
  }

  private static String operationClass(ThermodynamicOperations operations) {
    try {
      java.lang.reflect.Field field = ThermodynamicOperations.class.getDeclaredField("operation");
      field.setAccessible(true);
      return field.get(operations).getClass().getSimpleName();
    } catch (ReflectiveOperationException ex) {
      return ex.getClass().getSimpleName() + ": " + ex.getMessage();
    }
  }

  private static void vuDispatch() {
    section("vu_dispatch_above_pc");
    SystemInterface base = pure("pr", "propane", 300.0, 50.0);
    new ThermodynamicOperations(base).TPflash();
    base.init(3);
    double v = base.getVolume();
    double u = base.getInternalEnergy();
    kv("Vspec_m3", v);
    kv("Uspec_total_J", u);
    try {
      SystemInterface direct = pure("pr", "propane", 300.0, 50.0);
      new VUflashSingleComp(direct, v, u).run();
      printSystem("direct", direct);
    } catch (Exception ex) {
      txt("direct.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
    try {
      SystemInterface routed = pure("pr", "propane", 300.0, 50.0);
      ThermodynamicOperations operations = new ThermodynamicOperations(routed);
      operations.VUflash(v, u);
      txt("routed.operation_class", operationClass(operations));
      printSystem("routed", routed);
    } catch (Exception ex) {
      txt("routed.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("vu_dispatch_gas_span");
    SystemInterface gas = pure("pr", "propane", 300.0, 5.0);
    new ThermodynamicOperations(gas).TPflash();
    gas.init(3);
    double vGas = gas.getVolume();
    double uGas = gas.getInternalEnergy();
    kv("Vspec_m3", vGas);
    kv("Uspec_total_J", uGas);
    try {
      SystemInterface direct = pure("pr", "propane", 300.0, 5.0);
      new VUflashSingleComp(direct, vGas, uGas).run();
      printSystem("direct", direct);
    } catch (Exception ex) {
      txt("direct.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
    try {
      SystemInterface routed = pure("pr", "propane", 300.0, 5.0);
      ThermodynamicOperations operations = new ThermodynamicOperations(routed);
      operations.VUflash(vGas, uGas);
      txt("routed.operation_class", operationClass(operations));
      printSystem("routed", routed);
    } catch (Exception ex) {
      txt("routed.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
  }

  private static void repointed() {
    section("repoint_puflash");
    SystemInterface puBase = binary(300.0, 10.0);
    new ThermodynamicOperations(puBase).TPflash();
    puBase.init(3);
    double u = puBase.getInternalEnergy();
    kv("Uspec_total_J", u);
    try {
      SystemInterface trial = binary(300.0, 10.0);
      new PUflash(trial, u).run();
      printSystem("pu", trial);
    } catch (Exception ex) {
      txt("pu.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("repoint_thflash");
    SystemInterface thBase = binary(300.0, 10.0);
    new ThermodynamicOperations(thBase).TPflash();
    thBase.init(3);
    double h = thBase.getEnthalpy();
    kv("Hspec_total_J", h);
    try {
      SystemInterface trial = binary(300.0, 10.0);
      new THflash(trial, h).run();
      printSystem("th", trial);
    } catch (Exception ex) {
      txt("th.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("repoint_tsflash");
    SystemInterface tsBase = binary(300.0, 10.0);
    new ThermodynamicOperations(tsBase).TPflash();
    tsBase.init(3);
    double s = tsBase.getEntropy();
    kv("Sspec_total_J_per_K", s);
    try {
      SystemInterface trial = binary(300.0, 10.0);
      new TSFlash(trial, s).run();
      printSystem("ts", trial);
    } catch (Exception ex) {
      txt("ts.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("repoint_tuflash");
    SystemInterface tuBase = binary(300.0, 10.0);
    new ThermodynamicOperations(tuBase).TPflash();
    tuBase.init(3);
    double u2 = tuBase.getInternalEnergy();
    kv("Uspec_total_J", u2);
    try {
      SystemInterface trial = binary(300.0, 10.0);
      new TUflash(trial, u2).run();
      printSystem("tu", trial);
    } catch (Exception ex) {
      txt("tu.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("repoint_tvflash");
    SystemInterface tvBase = binary(300.0, 10.0);
    new ThermodynamicOperations(tvBase).TPflash();
    tvBase.init(3);
    double v2 = tvBase.getVolume();
    kv("Vspec_m3", v2);
    try {
      SystemInterface trial = binary(300.0, 5.0);
      new TVflash(trial, v2).run();
      printSystem("tv", trial);
    } catch (Exception ex) {
      txt("tv.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }

    section("repoint_vsflash_two_phase");
    SystemInterface vsBase = binary(330.0, 25.0);
    new ThermodynamicOperations(vsBase).TPflash();
    vsBase.init(3);
    double v3 = vsBase.getVolume();
    double s3 = vsBase.getEntropy();
    kv("Vspec_m3", v3);
    kv("Sspec_total_J_per_K", s3);
    try {
      SystemInterface trial = binary(330.0, 25.0);
      new VSflash(trial, v3, s3).run();
      printSystem("vs", trial);
    } catch (Exception ex) {
      txt("vs.error", ex.getClass().getSimpleName() + ": " + ex.getMessage());
    }
  }

  public static void main(String[] args) {
    Locale.setDefault(Locale.ROOT);
    phSingle("pr", "propane", 300.0, 5.0);
    phSingle("srk", "propane", 300.0, 5.0);
    phSingle("pr", "methane", 120.0, 5.0);
    phSingle("pr", "propane", 300.0, 50.0);
    psSingle("pr", "propane", 300.0, 5.0);
    psSingle("srk", "propane", 300.0, 5.0);
    psSingle("pr", "propane", 300.0, 50.0);
    seawater();
    ionic("co2_water_ions",
        electrolyte(283.15, 100.0,
            new String[] {"CO2", "water", "Na+", "Cl-"},
            new double[] {0.5, 1.0 / 0.01801528, 0.1, 0.1}));
    ionic("methane_meg_water_ions",
        electrolyte(283.15, 100.0,
            new String[] {"methane", "MEG", "water", "Na+", "Cl-"},
            new double[] {1.0, 0.5, 1.0 / 0.01801528, 0.1, 0.1}));
    ionic("methane_water_no_ions",
        electrolyte(283.15, 100.0,
            new String[] {"methane", "water"},
            new double[] {1.0, 1.0 / 0.01801528}));
    ionic("co2_excess_water",
        electrolyte(283.15, 100.0,
            new String[] {"CO2", "water", "Na+", "Cl-"},
            new double[] {60.0, 55.0, 0.1, 0.1}));
    vhQfunc();
    vuDispatch();
    repointed();
  }
}

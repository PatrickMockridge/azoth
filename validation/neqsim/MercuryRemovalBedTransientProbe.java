// The MercuryRemovalBed transient step and its condensable-contaminant screen.
//
// One block per case, `key=value`, Locale.ROOT. The bed's own getters are printed
// beside the intermediates `runTransient` computes but does not expose (cell geometry,
// inlet concentration, velocity, CFL sub-steps, kEff, effective capacity) and the
// estimator's own getters (`getLiquidMolarVolume`, `getSurfaceTension`).
//
//     javac -proc:none -cp neqsim-588eeac.jar MercuryRemovalBedTransientProbe.java
//     java -cp .:neqsim-588eeac.jar MercuryRemovalBedTransientProbe > captures/mercury_removal_bed_transient.tsv

import java.util.Locale;
import java.util.UUID;

import neqsim.physicalproperties.interfaceproperties.solidadsorption.CapillaryCondensationModel;
import neqsim.process.equipment.adsorber.MercuryRemovalBed;
import neqsim.process.equipment.stream.Stream;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public final class MercuryRemovalBedTransientProbe {
  private static final double R = 8.3144621;
  private static final double ARRHENIUS_R = 8.314;
  private static final double MW_HG_G_PER_MOL = 200.59;
  private static final double TEMPERATURE = 303.15;
  private static final double PRESSURE = 60.0;
  private static final double FLOW_KG_HR = 50000.0;
  private static final double CONTAMINANT_TEMPERATURE = 288.15;
  private static final double CONTAMINANT_PRESSURE = 115.0;
  private static final double CONTAMINANT_FLOW_KG_HR = 100000.0;

  private MercuryRemovalBedTransientProbe() {}

  public static void main(String[] args) {
    transientFreshAndSecond();
    transientPreload();
    transientNoMercury();
    transientBreakthrough();
    transientDefault50();
    transientReset();
    contaminantYSat();
    contaminantProps();
    contaminantKelvin6();
    contaminantSlit6();
    contaminantMicropore1();
    contaminantCondensing();
    contaminantApply();
    contaminantErrors();
    refusals();
  }

  // ======================================================================
  // Fluids and beds
  // ======================================================================

  private static SystemInterface fluidA(double temperature, double pressure, boolean mercury) {
    SystemInterface gas = new SystemSrkEos(temperature, pressure);
    gas.addComponent("methane", 0.85);
    gas.addComponent("ethane", 0.07);
    gas.addComponent("propane", 0.03);
    gas.addComponent("nitrogen", 0.04);
    if (mercury) {
      gas.addComponent("mercury", 1.0e-9);
    }
    gas.setMixingRule(2);
    return gas;
  }

  /** Rich gas at guard-bed conditions; the hydrocarbons are scaled by (1 - methanol). */
  private static SystemInterface fluidB(double methanol) {
    double scale = 1.0 - methanol;
    SystemSrkEos gas = new SystemSrkEos(CONTAMINANT_TEMPERATURE, CONTAMINANT_PRESSURE);
    gas.addComponent("methane", 0.8180 * scale);
    gas.addComponent("ethane", 0.0910 * scale);
    gas.addComponent("propane", 0.0430 * scale);
    gas.addComponent("n-butane", 0.0135 * scale);
    gas.addComponent("nitrogen", 0.0060 * scale);
    gas.addComponent("CO2", 0.0120 * scale);
    gas.addComponent("methanol", methanol);
    gas.addComponent("mercury", 1.0e-9);
    gas.setMixingRule(2);
    gas.setMultiPhaseCheck(true);
    return gas;
  }

  private static Stream feedA(double temperature, double pressure, boolean mercury) {
    Stream stream = new Stream("mercury feed", fluidA(temperature, pressure, mercury));
    stream.setFlowRate(FLOW_KG_HR, "kg/hr");
    stream.run();
    return stream;
  }

  private static Stream feedB(double methanol) {
    Stream stream = new Stream("contaminant feed", fluidB(methanol));
    stream.setFlowRate(CONTAMINANT_FLOW_KG_HR, "kg/hr");
    stream.run();
    return stream;
  }

  private static MercuryRemovalBed bed(Stream inlet) {
    MercuryRemovalBed bed = new MercuryRemovalBed("HgGuardBed", inlet);
    bed.setBedDiameter(1.5);
    bed.setBedLength(4.0);
    bed.setVoidFraction(0.40);
    bed.setSorbentType("PuraSpec");
    bed.setSorbentBulkDensity(1100.0);
    bed.setParticleDiameter(0.004);
    bed.setMaxMercuryCapacity(100000.0);
    bed.setReactionRateConstant(0.5);
    return bed;
  }

  private static MercuryRemovalBed contaminantBed(Stream inlet) {
    MercuryRemovalBed bed = new MercuryRemovalBed("HgGuardBedContaminant", inlet);
    bed.setBedDiameter(2.0);
    bed.setBedLength(4.0);
    bed.run();
    return bed;
  }

  private static int mercuryIndex(PhaseInterface phase) {
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      String name = phase.getComponent(i).getComponentName();
      if (name.equalsIgnoreCase("mercury") || name.equalsIgnoreCase("Hg")) {
        return i;
      }
    }
    return -1;
  }

  private static int componentIndex(PhaseInterface phase, String name) {
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      if (phase.getComponent(i).getComponentName().equalsIgnoreCase(name)) {
        return i;
      }
    }
    return -1;
  }

  // ======================================================================
  // Printing
  // ======================================================================

  private static void print(String key, double value) {
    System.out.printf(Locale.ROOT, "%s=%s%n", key, Double.toString(value));
  }

  private static void print(String key, int value) {
    System.out.printf(Locale.ROOT, "%s=%d%n", key, value);
  }

  private static void print(String key, String value) {
    System.out.printf(Locale.ROOT, "%s=%s%n", key, value);
  }

  private static void print(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s=%b%n", key, value);
  }

  private static void print(String key, double[] values) {
    StringBuilder out = new StringBuilder("[");
    for (int i = 0; i < values.length; i++) {
      if (i > 0) {
        out.append(", ");
      }
      out.append(Double.toString(values[i]));
    }
    out.append(']');
    print(key, out.toString());
  }

  private static void block(String name) {
    System.out.printf(Locale.ROOT, "%n%s%n", name);
  }

  @FunctionalInterface
  private interface ThrowingRunnable {
    void run() throws Exception;
  }

  private static void caught(String key, ThrowingRunnable action) {
    try {
      action.run();
      print(key + ".thrown", "none");
    } catch (Exception e) {
      print(key + ".exception", e.getClass().getSimpleName());
      print(key + ".message", String.valueOf(e.getMessage()));
    }
  }

  // ======================================================================
  // Transient state, geometry and outlet
  // ======================================================================

  private static void transientState(String prefix, MercuryRemovalBed bed) {
    print(prefix + ".number_of_cells", bed.getNumberOfCells());
    print(prefix + ".loading_profile_mg_kg", bed.getLoadingProfile());
    print(prefix + ".concentration_profile_ug_m3", bed.getConcentrationProfile());
    print(prefix + ".average_loading_mg_kg", bed.getAverageLoading());
    print(prefix + ".bed_utilisation", bed.getBedUtilisation());
    print(prefix + ".mtz_length_m", bed.getMassTransferZoneLength());
    print(prefix + ".breakthrough", bed.isBreakthroughOccurred());
    print(prefix + ".breakthrough_time_hours", bed.getBreakthroughTimeHours());
    print(prefix + ".elapsed_time_hours", bed.getElapsedTimeHours());
    print(prefix + ".removal_efficiency", bed.getRemovalEfficiency());
    print(prefix + ".bed_lifetime_hours", bed.estimateBedLifetime());
    print(prefix + ".pressure_drop_pa", bed.getPressureDrop());
  }

  private static void transientGeometry(String prefix, Stream inlet, MercuryRemovalBed bed, double dt) {
    SystemInterface system = inlet.getThermoSystem();
    system.init(1);
    PhaseInterface phase = system.getPhase(0);
    double diameter = bed.getBedDiameter();
    double length = bed.getBedLength();
    double area = Math.PI / 4.0 * diameter * diameter;
    double cells = bed.getNumberOfCells();
    double cellLength = length / cells;
    double cellVolume = area * cellLength;
    double cellVoidVolume = cellVolume * bed.getVoidFraction();
    double cellSorbentMass = cellVolume * (1.0 - bed.getVoidFraction())
        * bed.getSorbentBulkDensity();
    double rhoMol = phase.getDensity("mol/m3");
    int mercury = mercuryIndex(phase);
    double xHg = mercury >= 0 ? phase.getComponent(mercury).getx() : 0.0;
    double inletConc = xHg * rhoMol * MW_HG_G_PER_MOL * 1.0e6;
    double totalMoles = system.getTotalNumberOfMoles();
    double velocity = totalMoles / (rhoMol * area);
    double interstitial = velocity / bed.getVoidFraction();
    double maxDt = 0.8 * cellLength / Math.max(interstitial, 1.0e-10);
    int subSteps = Math.max(1, (int) Math.ceil(dt / maxDt));
    double subDt = dt / subSteps;
    double rate = bed.getReactionRateConstant()
        * Math.exp(-bed.getActivationEnergy() / ARRHENIUS_R
            * (1.0 / system.getTemperature() - 1.0 / bed.getReferenceTemperature()));
    double effectiveCapacity = bed.getMaxMercuryCapacity() * bed.getDegradationFactor();

    print(prefix + ".geometry.area_m2", area);
    print(prefix + ".geometry.cell_length_m", cellLength);
    print(prefix + ".geometry.cell_volume_m3", cellVolume);
    print(prefix + ".geometry.cell_void_volume_m3", cellVoidVolume);
    print(prefix + ".geometry.cell_sorbent_mass_kg", cellSorbentMass);
    print(prefix + ".inlet.mercury_index", mercury);
    print(prefix + ".inlet.mercury_x", xHg);
    print(prefix + ".inlet.density_kg_m3", phase.getDensity("kg/m3"));
    print(prefix + ".inlet.density_mol_m3", rhoMol);
    print(prefix + ".inlet.viscosity_pa_s", phase.getViscosity("kg/msec"));
    print(prefix + ".inlet.total_moles", totalMoles);
    print(prefix + ".inlet.hg_concentration_ug_m3", inletConc);
    print(prefix + ".derived.superficial_velocity_m_s", velocity);
    print(prefix + ".derived.interstitial_velocity_m_s", interstitial);
    print(prefix + ".derived.max_dt_s", maxDt);
    print(prefix + ".derived.sub_steps", subSteps);
    print(prefix + ".derived.sub_dt_s", subDt);
    print(prefix + ".derived.rate_constant_per_s", rate);
    print(prefix + ".derived.effective_capacity_mg_kg", effectiveCapacity);
    print(prefix + ".bed.sorbent_mass_kg", bed.getSorbentMass());
    print(prefix + ".bed.volume_m3", bed.getBedVolume());
  }

  /** The bed's steady run on a contaminant feed: the inputs the screen reads and its own result. */
  private static void steadySummary(String prefix, MercuryRemovalBed bed) {
    Stream inlet = (Stream) bed.getInletStream();
    SystemInterface inSys = inlet.getThermoSystem();
    print(prefix + ".inlet.molar_rate_mol_s", inlet.getMolarRate());
    print(prefix + ".inlet.total_moles", inSys.getTotalNumberOfMoles());
    for (int i = 0; i < inSys.getNumberOfComponents(); i++) {
      print(prefix + ".inlet.component." + i + ".name",
          inSys.getComponent(i).getComponentName());
      print(prefix + ".inlet.component." + i + ".z",
          inSys.getPhase(0).getComponent(i).getz());
    }
    inSys.init(1);
    PhaseInterface feedPhase = inSys.getPhase(0);
    print(prefix + ".feed.phase_count", inSys.getNumberOfPhases());
    print(prefix + ".feed.beta0", inSys.getBeta(0));
    print(prefix + ".feed.density_kg_m3", feedPhase.getDensity("kg/m3"));
    print(prefix + ".feed.density_mol_m3", feedPhase.getDensity("mol/m3"));
    print(prefix + ".feed.viscosity_pa_s", feedPhase.getViscosity("kg/msec"));
    print(prefix + ".result.removal_efficiency", bed.getRemovalEfficiency());
    print(prefix + ".result.bed_lifetime_hours", bed.estimateBedLifetime());
    print(prefix + ".result.pressure_drop_pa", bed.getPressureDrop());
    outletState(prefix, bed);
  }

  private static void outletState(String prefix, MercuryRemovalBed bed) {
    Stream outlet = (Stream) bed.getOutletStream();
    SystemInterface system = outlet.getThermoSystem();
    system.init(1);
    print(prefix + ".outlet.molar_rate_mol_s", outlet.getMolarRate());
    print(prefix + ".outlet.total_moles", system.getTotalNumberOfMoles());
    print(prefix + ".outlet.pressure_pa", system.getPressure("Pa"));
    print(prefix + ".outlet.pressure_bara", system.getPressure());
    print(prefix + ".outlet.temperature_k", system.getTemperature());
    print(prefix + ".outlet.phase_count", system.getNumberOfPhases());
    for (int i = 0; i < system.getNumberOfComponents(); i++) {
      print(prefix + ".outlet.component." + i + ".name",
          system.getPhase(0).getComponent(i).getComponentName());
      print(prefix + ".outlet.component." + i + ".z",
          system.getPhase(0).getComponent(i).getz());
    }
    PhaseInterface phase = system.getPhase(0);
    print(prefix + ".outlet.phase0_beta", system.getBeta(0));
    int mercury = mercuryIndex(phase);
    if (mercury >= 0) {
      print(prefix + ".outlet.mercury_component_moles",
          phase.getComponent(mercury).getNumberOfmoles());
      print(prefix + ".outlet.mercury_x", phase.getComponent(mercury).getx());
    }
    print(prefix + ".outlet.phase0_density_kg_m3", phase.getDensity("kg/m3"));
    print(prefix + ".outlet.phase0_density_mol_m3", phase.getDensity("mol/m3"));
    print(prefix + ".outlet.phase0_viscosity_pa_s", phase.getViscosity("kg/msec"));
  }

  // ======================================================================
  // Transient blocks
  // ======================================================================

  private static void transientFreshAndSecond() {
    block("mercury_bed_transient_fresh_5");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setNumberOfCells(5);
    bed.setCalculateSteadyState(false);
    transientGeometry("fresh_5", inlet, bed, 60.0);
    transientState("fresh_5.before", bed);
    bed.runTransient(60.0, UUID.randomUUID());
    transientState("fresh_5.after", bed);
    outletState("fresh_5", bed);

    block("mercury_bed_transient_second_step");
    bed.runTransient(60.0, UUID.randomUUID());
    transientState("second_step", bed);
    outletState("second_step", bed);
  }

  private static void transientPreload() {
    block("mercury_bed_transient_preload");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setNumberOfCells(5);
    bed.setCalculateSteadyState(false);
    bed.preloadBed(0.5);
    transientState("preload.before", bed);
    bed.runTransient(60.0, UUID.randomUUID());
    transientState("preload.after", bed);
    outletState("preload", bed);
  }

  private static void transientNoMercury() {
    block("mercury_bed_transient_no_mercury");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, false);
    MercuryRemovalBed bed = bed(inlet);
    bed.setNumberOfCells(5);
    bed.setCalculateSteadyState(false);
    transientState("no_mercury.before", bed);
    bed.runTransient(60.0, UUID.randomUUID());
    transientState("no_mercury.after", bed);
    outletState("no_mercury", bed);
  }

  private static void transientBreakthrough() {
    block("mercury_bed_transient_breakthrough");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setNumberOfCells(5);
    bed.setCalculateSteadyState(false);
    UUID id = UUID.randomUUID();
    // Carry the elapsed clock to ten hours on a fresh bed (no breakthrough at this load),
    // then make the bed spent without resetting the clock.
    for (int i = 0; i < 10; i++) {
      bed.runTransient(3600.0, id);
    }
    bed.preloadBed(1.0);
    transientState("breakthrough.before", bed);
    bed.runTransient(60.0, id);
    transientState("breakthrough.after", bed);
    outletState("breakthrough", bed);
  }

  private static void transientDefault50() {
    block("mercury_bed_transient_default_50");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setCalculateSteadyState(false);
    transientGeometry("default_50", inlet, bed, 60.0);
    transientState("default_50.before", bed);
    bed.runTransient(60.0, UUID.randomUUID());
    transientState("default_50.after", bed);
    outletState("default_50", bed);
  }

  private static void transientReset() {
    block("mercury_bed_transient_reset");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setNumberOfCells(5);
    bed.setCalculateSteadyState(false);
    bed.runTransient(60.0, UUID.randomUUID());
    transientState("reset.after_step", bed);
    bed.resetBed();
    transientState("reset.after_reset", bed);
  }

  // ======================================================================
  // Contaminant blocks
  // ======================================================================

  /** The flashed gas-phase methanol mole fraction at bulk saturation, filled by the y_sat block. */
  private static double methanolSaturation = Double.NaN;

  private static void contaminantYSat() {
    block("mercury_bed_contaminant_y_sat");
    SystemSrkEos gas = new SystemSrkEos(CONTAMINANT_TEMPERATURE, CONTAMINANT_PRESSURE);
    gas.addComponent("methane", 0.8180);
    gas.addComponent("ethane", 0.0910);
    gas.addComponent("propane", 0.0430);
    gas.addComponent("n-butane", 0.0135);
    gas.addComponent("nitrogen", 0.0060);
    gas.addComponent("CO2", 0.0120);
    gas.addComponent("methanol", 5.0);
    gas.setMixingRule(2);
    gas.setMultiPhaseCheck(true);
    ThermodynamicOperations ops = new ThermodynamicOperations(gas);
    ops.TPflash();
    gas.initProperties();
    print("y_sat.phase_count", gas.getNumberOfPhases());
    int gasPhase = -1;
    for (int p = 0; p < gas.getNumberOfPhases(); p++) {
      PhaseInterface phase = gas.getPhase(p);
      print("y_sat.phase." + p + ".name", phase.getPhaseTypeName());
      print("y_sat.phase." + p + ".beta", gas.getBeta(p));
      print("y_sat.phase." + p + ".methanol_x", phase.getComponent("methanol").getx());
      print("y_sat.phase." + p + ".density_kg_m3", phase.getDensity("kg/m3"));
      if ("gas".equalsIgnoreCase(phase.getPhaseTypeName())) {
        gasPhase = p;
      }
    }
    if (gasPhase < 0) {
      throw new IllegalStateException("The excess-methanol flash has no gas phase");
    }
    methanolSaturation = gas.getPhase(gasPhase).getComponent("methanol").getx();
    print("y_sat.methanol_saturation_mole_fraction", methanolSaturation);
  }

  private static void contaminantProps() {
    double ySat = methanolSaturation;

    block("mercury_bed_contaminant_props");
    Stream inlet = feedB(200.0e-6);
    MercuryRemovalBed bed = contaminantBed(inlet);
    steadySummary("props", bed);
    SystemInterface system = bed.getOutletStream().getThermoSystem();
    system.init(1);
    PhaseInterface phase = system.getPhase(0);
    print("props.outlet_phase_count", system.getNumberOfPhases());
    print("props.outlet_beta0", system.getBeta(0));
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      print("props.component." + i + ".name", phase.getComponent(i).getComponentName());
      print("props.component." + i + ".tc_k", phase.getComponent(i).getTC());
      print("props.component." + i + ".pc_bara", phase.getComponent(i).getPC());
      print("props.component." + i + ".omega", phase.getComponent(i).getAcentricFactor());
      print("props.component." + i + ".critical_volume_cm3_mol",
          phase.getComponent(i).getCriticalVolume());
      print("props.component." + i + ".parachor", phase.getComponent(i).getParachorParameter());
      print("props.component." + i + ".x", phase.getComponent(i).getx());
    }

    int methanol = componentIndex(phase, "methanol");
    print("props.methanol_index", methanol);
    print("props.methanol_x", phase.getComponent(methanol).getx());
    print("props.y_sat", ySat);
    print("props.relative_saturation", phase.getComponent(methanol).getx() / ySat);

    CapillaryCondensationModel model = new CapillaryCondensationModel(system);
    model.setPoreType(CapillaryCondensationModel.PoreType.CYLINDRICAL);
    model.setTotalPoreVolume(0.35);
    model.setMeanPoreRadius(6.0);
    model.setAdsorbedLayerThickness(0.0);
    model.setSaturationMoleFraction(methanol, ySat);
    model.setRelativeSaturationBasis(
        CapillaryCondensationModel.RelativeSaturationBasis.SATURATION_MOLE_FRACTION);
    double onset = model.getCondensationPressure(6.0, methanol, 0);
    print("props.methanol_liquid_molar_volume_m3_mol", model.getLiquidMolarVolume(methanol));
    print("props.methanol_surface_tension_n_m", model.getSurfaceTension(methanol));
    print("props.methanol_kelvin_onset", onset);
    print("props.methanol_max_allowable_mole_fraction",
        model.getMaxAllowableMoleFraction(methanol, 6.0, 0));
  }

  private static MercuryRemovalBed contaminantCase(String blockName, String tag, double methanol,
      double poreRadiusNm, CapillaryCondensationModel.PoreType poreType,
      double dubininEnergy, double affinity) {
    block(blockName);
    Stream inlet = feedB(methanol);
    MercuryRemovalBed bed = contaminantBed(inlet);
    steadySummary(tag, bed);
    bed.setSorbentPoreRadius(poreRadiusNm);
    bed.setSorbentPoreVolume(0.35);
    bed.setSorbentPoreType(poreType);
    bed.setDubininCharacteristicEnergy(dubininEnergy);
    bed.setDubininAffinityCoefficient(affinity);
    return bed;
  }

  private static void printAssessment(String prefix, MercuryRemovalBed.ContaminantAssessment a) {
    print(prefix + ".component", a.component);
    print(prefix + ".mole_fraction", a.moleFraction);
    print(prefix + ".saturation_mole_fraction", a.saturationMoleFraction);
    print(prefix + ".relative_saturation", a.relativeSaturation);
    print(prefix + ".kelvin_onset", a.kelvinOnset);
    print(prefix + ".max_allowable_mole_fraction", a.maxAllowableMoleFraction);
    print(prefix + ".pore_filling_fraction", a.poreFillingFraction);
    print(prefix + ".mechanism", a.mechanism);
    print(prefix + ".condensation_expected", a.condensationExpected);
  }

  private static void contaminantKelvin6() {
    double ySat = methanolSaturation;
    MercuryRemovalBed bed = contaminantCase("mercury_bed_contaminant_kelvin_6", "kelvin_6",
        200.0e-6, 6.0,
        CapillaryCondensationModel.PoreType.CYLINDRICAL, 8000.0, 1.0);
    printAssessment("kelvin_6", bed.assessContaminant("methanol", ySat));
  }

  private static void contaminantSlit6() {
    double ySat = methanolSaturation;
    MercuryRemovalBed bed = contaminantCase("mercury_bed_contaminant_slit_6", "slit_6",
        200.0e-6, 6.0,
        CapillaryCondensationModel.PoreType.SLIT, 8000.0, 1.0);
    printAssessment("slit_6", bed.assessContaminant("methanol", ySat));
  }

  private static void contaminantMicropore1() {
    double ySat = methanolSaturation;
    MercuryRemovalBed bed = contaminantCase("mercury_bed_contaminant_micropore_1", "micropore_1",
        200.0e-6, 1.0,
        CapillaryCondensationModel.PoreType.CYLINDRICAL, 8000.0, 1.0);
    double temperature = bed.getOutletStream().getThermoSystem().getTemperature();
    double limiting = Math.exp(-bed.getDubininAffinityCoefficient()
        * bed.getDubininCharacteristicEnergy() / (R * temperature)
        * Math.sqrt(-Math.log(0.05)));
    print("micropore_1.limiting_activity", limiting);
    printAssessment("micropore_1", bed.assessContaminant("methanol", ySat));
  }

  private static void contaminantCondensing() {
    double ySat = methanolSaturation;
    double methanol = 0.0048;
    MercuryRemovalBed bed = contaminantCase("mercury_bed_contaminant_condensing", "condensing",
        methanol, 6.0,
        CapillaryCondensationModel.PoreType.CYLINDRICAL, 8000.0, 1.0);
    printAssessment("condensing", bed.assessContaminant("methanol", ySat));
  }

  private static void contaminantApply() {
    double ySat = methanolSaturation;
    MercuryRemovalBed bed = contaminantCase("mercury_bed_contaminant_apply", "apply",
        1500.0e-6, 1.0,
        CapillaryCondensationModel.PoreType.CYLINDRICAL, 8000.0, 1.0);
    print("apply.degradation_before", bed.getDegradationFactor());
    MercuryRemovalBed.ContaminantAssessment a = bed.applyContaminantDegradation("methanol", ySat);
    printAssessment("apply.assessment", a);
    print("apply.degradation_after", bed.getDegradationFactor());
    bed.run();
    print("apply.removal_efficiency", bed.getRemovalEfficiency());
    print("apply.bed_lifetime_hours", bed.estimateBedLifetime());
    print("apply.pressure_drop_pa", bed.getPressureDrop());
  }

  private static void contaminantErrors() {
    block("mercury_bed_contaminant_errors");
    double ySat = methanolSaturation;
    caught("errors.not_run", () -> new MercuryRemovalBed("not run")
        .assessContaminant("methanol", 1.0e-3));
    MercuryRemovalBed bed = contaminantBed(feedB(200.0e-6));
    bed.setSorbentPoreRadius(6.0);
    caught("errors.y_sat_zero", () -> bed.assessContaminant("methanol", 0.0));
    caught("errors.y_sat_above_one", () -> bed.assessContaminant("methanol", 1.5));
    caught("errors.component_absent", () -> bed.assessContaminant("ethanol", ySat));
    caught("errors.pore_radius_zero", () -> bed.setSorbentPoreRadius(0.0));
    caught("errors.pore_volume_zero", () -> bed.setSorbentPoreVolume(0.0));
    caught("errors.dubinin_energy_zero", () -> bed.setDubininCharacteristicEnergy(0.0));
    caught("errors.affinity_zero", () -> bed.setDubininAffinityCoefficient(0.0));
    caught("errors.pore_type_null", () -> bed.setSorbentPoreType(null));
  }

  private static void refusals() {
    block("mercury_bed_transient_refusals");
    Stream inlet = feedA(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setNumberOfCells(1);
    print("refusals.cells_one_clamped", bed.getNumberOfCells());
    bed.setNumberOfCells(0);
    print("refusals.cells_zero_clamped", bed.getNumberOfCells());

    MercuryRemovalBed preloaded = bed(feedA(TEMPERATURE, PRESSURE, true));
    preloaded.setNumberOfCells(5);
    preloaded.preloadBed(-0.5);
    print("refusals.preload_negative.average_loading_mg_kg", preloaded.getAverageLoading());

    MercuryRemovalBed stepped = bed(feedA(TEMPERATURE, PRESSURE, true));
    stepped.setNumberOfCells(5);
    stepped.setCalculateSteadyState(false);
    stepped.runTransient(60.0, UUID.randomUUID());
    stepped.setNumberOfCells(8);
    caught("refusals.cells_changed_after_step", stepped::getLoadingProfile);
    print("refusals.cells_changed_after_step.number_of_cells", stepped.getNumberOfCells());
  }
}

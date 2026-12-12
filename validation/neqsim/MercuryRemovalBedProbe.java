// The steady MercuryRemovalBed, its mechanical design and its cost estimate.
//
// One case per block, `key=value`, Locale.ROOT. The bed's own getters are printed
// beside the phase state the class reads (density, viscosity, phase-0 mercury) and
// the intermediates its `run` computes but does not expose (u, tau, kEff, NTU, eta,
// removed moles). The omitted quantities are the transient grid's.
//
//     javac -proc:none -cp neqsim-588eeac.jar MercuryRemovalBedProbe.java
//     java -cp .:neqsim-588eeac.jar MercuryRemovalBedProbe > captures/mercury_removal_bed.tsv

import java.util.List;
import java.util.Locale;
import java.util.Map;

import neqsim.process.costestimation.adsorber.MercuryRemovalCostEstimate;
import neqsim.process.equipment.adsorber.MercuryRemovalBed;
import neqsim.process.equipment.stream.Stream;
import neqsim.process.mechanicaldesign.adsorber.MercuryRemovalMechanicalDesign;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.util.validation.ValidationResult;

public final class MercuryRemovalBedProbe {
  private static final double R = 8.3144621;
  private static final double ARRHENIUS_R = 8.314;
  private static final double MW_HG_KG = 0.20059;
  private static final double TEMPERATURE = 303.15;
  private static final double PRESSURE = 60.0;
  private static final double FLOW_KG_HR = 50000.0;

  private MercuryRemovalBedProbe() {}

  public static void main(String[] args) {
    reference();
    degraded();
    noMercury();
    bypassClamped();
    pressureDropOff();
    twoPhase();
    designAndCost();
    refusals();
  }

  private static SystemInterface fluid(double temperature, double pressure, boolean mercury) {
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

  private static Stream feed(double temperature, double pressure, boolean mercury) {
    Stream stream = new Stream("mercury feed", fluid(temperature, pressure, mercury));
    stream.setFlowRate(FLOW_KG_HR, "kg/hr");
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

  private static int mercuryIndex(PhaseInterface phase) {
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      String name = phase.getComponent(i).getComponentName();
      if (name.equalsIgnoreCase("mercury") || name.equalsIgnoreCase("Hg")) {
        return i;
      }
    }
    return -1;
  }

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

  private static void block(String name) {
    System.out.printf(Locale.ROOT, "%n%s%n", name);
  }

  private static void inputs(String prefix, Stream inlet, MercuryRemovalBed bed) {
    SystemInterface system = inlet.getThermoSystem();
    print(prefix + ".temperature_k", system.getTemperature());
    print(prefix + ".pressure_bara", system.getPressure());
    print(prefix + ".pressure_pa", system.getPressure("Pa"));
    print(prefix + ".flow_kg_hr", inlet.getFlowRate("kg/hr"));
    print(prefix + ".molar_rate_mol_s", inlet.getMolarRate());
    print(prefix + ".total_moles", system.getTotalNumberOfMoles());
    for (int i = 0; i < system.getNumberOfComponents(); i++) {
      print(prefix + ".component." + i + ".name", system.getComponent(i).getComponentName());
      print(prefix + ".component." + i + ".z", system.getPhase(0).getComponent(i).getz());
    }
    print(prefix + ".bed_diameter_m", bed.getBedDiameter());
    print(prefix + ".bed_length_m", bed.getBedLength());
    print(prefix + ".void_fraction", bed.getVoidFraction());
    print(prefix + ".sorbent_type", bed.getSorbentType());
    print(prefix + ".sorbent_bulk_density_kg_m3", bed.getSorbentBulkDensity());
    print(prefix + ".particle_diameter_m", bed.getParticleDiameter());
    print(prefix + ".max_mercury_capacity_mg_kg", bed.getMaxMercuryCapacity());
    print(prefix + ".reaction_rate_constant_per_s", bed.getReactionRateConstant());
    print(prefix + ".activation_energy_j_mol", bed.getActivationEnergy());
    print(prefix + ".reference_temperature_k", bed.getReferenceTemperature());
    print(prefix + ".degradation_factor", bed.getDegradationFactor());
    print(prefix + ".bypass_fraction", bed.getBypassFraction());
    print(prefix + ".replacement_utilisation", bed.getReplacementUtilisation());
  }

  private static void inletPhase(String prefix, Stream inlet, MercuryRemovalBed bed) {
    SystemInterface system = inlet.getThermoSystem();
    system.init(1);
    PhaseInterface phase = system.getPhase(0);
    print(prefix + ".inlet.phase_count", system.getNumberOfPhases());
    print(prefix + ".inlet.beta0", system.getBeta(0));
    print(prefix + ".inlet.total_moles", system.getTotalNumberOfMoles());
    print(prefix + ".inlet.phase0_moles", phase.getNumberOfMolesInPhase());
    print(prefix + ".inlet.phase0_z_factor", phase.getZ());
    print(prefix + ".inlet.density_kg_m3", phase.getDensity("kg/m3"));
    print(prefix + ".inlet.density_mol_m3", phase.getDensity("mol/m3"));
    print(prefix + ".inlet.molar_mass_kg_mol", phase.getMolarMass());
    print(prefix + ".inlet.molar_volume_raw", phase.getMolarVolume());
    print(prefix + ".inlet.molar_volume_si", phase.getMolarVolume("m3/mol"));
    print(prefix + ".inlet.viscosity_pa_s", phase.getViscosity("kg/msec"));
    print(prefix + ".inlet.zrt_volume_si",
        phase.getZ() * R * system.getTemperature() / system.getPressure("Pa"));
    int mercury = mercuryIndex(phase);
    print(prefix + ".inlet.mercury_index", mercury);
    if (mercury >= 0) {
      print(prefix + ".inlet.mercury_x", phase.getComponent(mercury).getx());
      print(prefix + ".inlet.mercury_moles", phase.getComponent(mercury).getNumberOfmoles());
    }
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      print(prefix + ".inlet.component." + i + ".volume_correction",
          phase.getComponent(i).getVolumeCorrection());
      print(prefix + ".inlet.component." + i + ".volume_correction_t",
          phase.getComponent(i).getVolumeCorrectionT());
    }
    for (int p = 0; p < system.getNumberOfPhases(); p++) {
      PhaseInterface other = system.getPhase(p);
      print(prefix + ".inlet.phase." + p + ".beta", system.getBeta(p));
      print(prefix + ".inlet.phase." + p + ".moles", other.getNumberOfMolesInPhase());
      print(prefix + ".inlet.phase." + p + ".z_factor", other.getZ());
      print(prefix + ".inlet.phase." + p + ".density_kg_m3", other.getDensity("kg/m3"));
      print(prefix + ".inlet.phase." + p + ".density_mol_m3", other.getDensity("mol/m3"));
      if (mercury >= 0) {
        print(prefix + ".inlet.phase." + p + ".mercury_x",
            other.getComponent(mercury).getx());
        print(prefix + ".inlet.phase." + p + ".mercury_component_moles",
            other.getComponent(mercury).getNumberOfmoles());
      }
    }
    print(prefix + ".bed_sorbent_mass_kg", bed.getSorbentMass());
    print(prefix + ".bed_volume_m3", bed.getBedVolume());
  }

  private static void derived(String prefix, Stream inlet, MercuryRemovalBed bed) {
    SystemInterface system = inlet.getThermoSystem();
    PhaseInterface phase = system.getPhase(0);
    int mercury = mercuryIndex(phase);
    double diameter = bed.getBedDiameter();
    double length = bed.getBedLength();
    double area = Math.PI / 4.0 * diameter * diameter;
    double volume = area * length;
    double rhoMol = phase.getDensity("mol/m3");
    double totalMoles = system.getTotalNumberOfMoles();
    double velocity = totalMoles / (rhoMol * area);
    double residence = bed.getVoidFraction() * volume
        / Math.max(velocity * area, 1.0e-12);
    double rate = bed.getReactionRateConstant()
        * Math.exp(-bed.getActivationEnergy() / ARRHENIUS_R
            * (1.0 / system.getTemperature() - 1.0 / bed.getReferenceTemperature()));
    double ntu = rate * residence * bed.getDegradationFactor();
    double efficiency = (1.0 - bed.getBypassFraction()) * (1.0 - Math.exp(-ntu));
    print(prefix + ".derived.area_m2", area);
    print(prefix + ".derived.volume_m3", volume);
    print(prefix + ".derived.superficial_velocity_m_s", velocity);
    print(prefix + ".derived.residence_time_s", residence);
    print(prefix + ".derived.rate_constant_per_s", rate);
    print(prefix + ".derived.ntu", ntu);
    print(prefix + ".derived.efficiency", efficiency);
    if (mercury >= 0) {
      double inletMercury = phase.getComponent(mercury).getNumberOfmoles();
      double removed = Math.min(efficiency * inletMercury, 0.9999 * inletMercury);
      print(prefix + ".derived.inlet_mercury_moles", inletMercury);
      print(prefix + ".derived.removed_moles", removed);
    }
  }

  private static void getters(String prefix, MercuryRemovalBed bed) {
    print(prefix + ".result.pressure_drop_pa", bed.getPressureDrop());
    print(prefix + ".result.pressure_drop_bar", bed.getPressureDrop("bar"));
    print(prefix + ".result.removal_efficiency", bed.getRemovalEfficiency());
    print(prefix + ".result.average_loading_mg_kg", bed.getAverageLoading());
    print(prefix + ".result.bed_utilisation", bed.getBedUtilisation());
    print(prefix + ".result.mtz_length_m", bed.getMassTransferZoneLength());
    print(prefix + ".result.bed_lifetime_hours", bed.estimateBedLifetime());
    print(prefix + ".result.breakthrough", bed.isBreakthroughOccurred());
    print(prefix + ".result.breakthrough_time_hours", bed.getBreakthroughTimeHours());
    print(prefix + ".result.elapsed_time_hours", bed.getElapsedTimeHours());
  }

  private static void outlet(String prefix, MercuryRemovalBed bed) {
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
      print(prefix + ".outlet.component." + i + ".z", system.getPhase(0).getComponent(i).getz());
    }
    PhaseInterface phase = system.getPhase(0);
    print(prefix + ".outlet.phase0_beta", system.getBeta(0));
    print(prefix + ".outlet.phase0_enthalpy_j_mol",
        phase.getEnthalpy() / phase.getNumberOfMolesInPhase());
    int mercury = mercuryIndex(phase);
    if (mercury >= 0) {
      // The phase's component getter returns the system-total mercury moles; summing it
      // over phases would double-count a two-phase outlet.
      print(prefix + ".outlet.mercury_component_moles",
          phase.getComponent(mercury).getNumberOfmoles());
      print(prefix + ".outlet.mercury_z_times_n",
          phase.getComponent(mercury).getz() * system.getTotalNumberOfMoles());
    }
  }

  private static void steady(String prefix, Stream inlet, MercuryRemovalBed bed) {
    inputs(prefix, inlet, bed);
    inletPhase(prefix, inlet, bed);
    derived(prefix, inlet, bed);
    getters(prefix, bed);
    outlet(prefix, bed);
  }

  private static void reference() {
    block("mercury_bed_reference");
    Stream inlet = feed(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.run();
    steady("reference", inlet, bed);
  }

  private static void degraded() {
    block("mercury_bed_degraded");
    Stream inlet = feed(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setDegradationFactor(0.001);
    bed.run();
    steady("degraded", inlet, bed);
  }

  private static void noMercury() {
    block("mercury_bed_no_mercury");
    Stream inlet = feed(TEMPERATURE, PRESSURE, false);
    MercuryRemovalBed bed = bed(inlet);
    bed.run();
    steady("no_mercury", inlet, bed);
  }

  private static void bypassClamped() {
    block("mercury_bed_bypass_clamped");
    Stream inlet = feed(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setBypassFraction(2.0);
    bed.setDegradationFactor(-0.2);
    bed.setReplacementUtilisation(0.0);
    print("bypass_clamped.bypass_fraction", bed.getBypassFraction());
    print("bypass_clamped.degradation_factor", bed.getDegradationFactor());
    print("bypass_clamped.replacement_utilisation", bed.getReplacementUtilisation());
    bed.run();
    steady("bypass_clamped", inlet, bed);
  }

  private static void pressureDropOff() {
    block("mercury_bed_pressure_drop_off");
    Stream inlet = feed(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.setCalculatePressureDrop(false);
    bed.run();
    steady("pressure_drop_off", inlet, bed);
  }

  private static void twoPhase() {
    block("mercury_bed_two_phase");
    SystemInterface gas = new SystemSrkEos(250.0, 30.0);
    gas.addComponent("methane", 0.60);
    gas.addComponent("ethane", 0.07);
    gas.addComponent("propane", 0.05);
    gas.addComponent("nitrogen", 0.02);
    gas.addComponent("n-hexane", 0.26);
    gas.addComponent("mercury", 1.0e-9);
    gas.setMixingRule(2);
    Stream inlet = new Stream("mercury two-phase feed", gas);
    inlet.setFlowRate(FLOW_KG_HR, "kg/hr");
    inlet.run();
    MercuryRemovalBed bed = bed(inlet);
    bed.run();
    steady("two_phase", inlet, bed);
  }

  private static void designAndCost() {
    block("mercury_bed_design");
    Stream inlet = feed(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    bed.run();
    bed.initMechanicalDesign();
    MercuryRemovalMechanicalDesign design = bed.getMechanicalDesign();
    design.setMaxOperationPressure(60.0);
    design.setMaxOperationTemperature(333.15);
    design.calcDesign();
    print("design.max_operation_pressure_bara", design.getMaxOperationPressure());
    print("design.max_design_pressure_bara", design.getMaxDesignPressure());
    print("design.wall_thickness_mm", design.getWallThickness());
    print("design.inner_diameter_m", design.getInnerDiameter());
    print("design.outer_diameter_m", design.getOuterDiameter());
    print("design.material_grade", design.getMaterialGrade());
    print("design.design_standard_code", design.getDesignStandardCode());
    print("design.sorbent_charge_weight_kg", design.getSorbentChargeWeight());
    print("design.internals_weight_kg", design.getInternalsWeight());
    print("design.vessel_shell_weight_kg", design.getWeigthVesselShell());
    print("design.nozzle_weight_kg", design.getWeightNozzle());
    print("design.piping_weight_kg", design.getWeightPiping());
    print("design.structural_weight_kg", design.getWeightStructualSteel());
    print("design.electrical_weight_kg", design.getWeightElectroInstrument());
    print("design.dry_weight_kg",
        design.getWeigthVesselShell() + design.getInternalsWeight() + design.getWeightNozzle());
    print("design.total_weight_kg", design.getWeightTotal());
    print("design.module_width_m", design.getModuleWidth());
    print("design.module_length_m", design.getModuleLength());
    print("design.module_height_m", design.getModuleHeight());
    List<Map<String, Object>> bom = design.generateBillOfMaterials();
    print("design.bom.count", bom.size());
    for (int i = 0; i < bom.size(); i++) {
      Map<String, Object> row = bom.get(i);
      print("design.bom." + i + ".item", String.valueOf(row.get("item")));
      print("design.bom." + i + ".material", String.valueOf(row.get("material")));
      print("design.bom." + i + ".weight_kg", String.valueOf(row.get("weight_kg")));
    }
    design.calculateCostEstimate();
    MercuryRemovalCostEstimate cost = design.getCostEstimate();
    print("cost.sorbent_unit_price_usd_kg", cost.getSorbentUnitPrice());
    print("cost.steel_cost_per_kg_usd", cost.getSteelCostPerKg());
    print("cost.installation_factor", cost.getInstallationFactor());
    print("cost.material_factor", cost.getMaterialFactor());
    print("cost.purchased_equipment_cost_usd", cost.getPurchasedEquipmentCost());
    print("cost.bare_module_cost_usd", cost.getBareModuleCost());
    print("cost.total_module_cost_usd", cost.getTotalModuleCost());
    print("cost.grass_roots_cost_usd", cost.getGrassRootsCost());
    print("cost.installation_man_hours", cost.getInstallationManHours());
    print("cost.sorbent_replacement_cost_usd", cost.getSorbentReplacementCost());
    print("cost.annual_sorbent_cost_5yr_usd", cost.getAnnualSorbentCost(5.0));
    print("cost.annual_sorbent_cost_10yr_usd", cost.getAnnualSorbentCost(10.0));
    print("cost.annual_operating_cost_usd", cost.calcAnnualOperatingCost(0.0, 0.0, 0.0, 0));
    print("cost.total_cost_usd", cost.getTotalCost());
  }

  private static void refusals() {
    block("mercury_bed_refusals");
    refusal("diameter_zero", bed -> bed.setBedDiameter(0.0));
    refusal("length_zero", bed -> bed.setBedLength(0.0));
    refusal("void_zero", bed -> bed.setVoidFraction(0.0));
    refusal("void_one", bed -> bed.setVoidFraction(1.0));
    refusal("capacity_zero", bed -> bed.setMaxMercuryCapacity(0.0));
    refusal("degradation_negative", bed -> bed.setDegradationFactor(-0.2));
    refusal("bypass_one", bed -> bed.setBypassFraction(2.0));
  }

  @FunctionalInterface
  private interface Mutation {
    void apply(MercuryRemovalBed bed);
  }

  private static void refusal(String name, Mutation mutation) {
    Stream inlet = feed(TEMPERATURE, PRESSURE, true);
    MercuryRemovalBed bed = bed(inlet);
    mutation.apply(bed);
    ValidationResult result = bed.validateSetup();
    print("refusals." + name + ".valid", result.isValid());
    print("refusals." + name + ".error_count", result.getErrors().size());
    for (int i = 0; i < result.getErrors().size(); i++) {
      ValidationResult.ValidationIssue issue = result.getErrors().get(i);
      print("refusals." + name + ".error." + i + ".category", issue.getCategory());
      print("refusals." + name + ".error." + i + ".message", issue.getMessage());
    }
    print("refusals." + name + ".bed_diameter", bed.getBedDiameter());
    print("refusals." + name + ".bed_length", bed.getBedLength());
    print("refusals." + name + ".void_fraction", bed.getVoidFraction());
    print("refusals." + name + ".max_mercury_capacity", bed.getMaxMercuryCapacity());
    print("refusals." + name + ".degradation_factor", bed.getDegradationFactor());
    print("refusals." + name + ".bypass_fraction", bed.getBypassFraction());
  }
}

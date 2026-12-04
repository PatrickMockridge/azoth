// FlowAssuranceSolidsProbe - the flow-assurance solids at the pin, printed so each can be ported.
//
// Four classes, one JVM run: the silica saturation index and its PHREEQC dissolution constants;
// the naphthenate precipitation scenario and its Levenberg-Marquardt regression; and the calibrated
// solid asphaltene model - its interaction parameters, fugacities, onsets and precipitated fraction.
//
// The upstream tests are the states: SilicaScaleSaturationTest's five PHREEQC-Pitzer rows,
// NaphthenatePrecipitationModelTest's reference/CO2/calcium-limited scenarios and its synthetic
// recovery fit, and AsphalteneSolidModelTest's host fluid and condensate blends. The component
// cards are printed because the case inputs are the rows the port assembles a mixture from.
//
//   ../../tools/gated.sh javac -proc:none -cp neqsim-0e34f48.jar FlowAssuranceSolidsProbe.java
//   ../../tools/gated.sh java -cp .:neqsim-0e34f48.jar FlowAssuranceSolidsProbe > captures/flow_assurance_solids_probe.tsv

import java.util.Locale;
import neqsim.pvtsimulation.flowassurance.AsphalteneSolidModel;
import neqsim.pvtsimulation.flowassurance.NaphthenateModelFitting;
import neqsim.pvtsimulation.flowassurance.NaphthenatePrecipitationModel;
import neqsim.pvtsimulation.flowassurance.SilicaScaleSaturation;
import neqsim.pvtsimulation.flowassurance.SilicaScaleSaturation.Mineral;
import neqsim.thermo.component.ComponentInterface;
import neqsim.thermo.phase.PhaseInterface;
import neqsim.thermo.system.SystemInterface;
import neqsim.thermo.system.SystemPrEos;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;

public class FlowAssuranceSolidsProbe {

  private static void row(String key, double value) {
    System.out.printf(Locale.ROOT, "%s = %.17g%n", key, value);
  }

  private static void row(String key, String value) {
    System.out.println(key + " = " + value);
  }

  private static void guard(String label, Runnable call) {
    try {
      call.run();
      System.out.println("guard[" + label + "] = no_refusal");
    } catch (RuntimeException failure) {
      System.out.println(
          "guard[" + label + "] = " + failure.getClass().getSimpleName() + ":" + failure.getMessage());
    }
  }

  // ─── silica ───────────────────────────────────────────────────────────────

  private static void silica() {
    System.out.println("# --- SilicaScaleSaturation ---");
    // The five PHREEQC 3.7.3 Pitzer rows of the upstream test: T, log silicic acid activity,
    // log water activity.
    double[][] reference = {
        {298.15, -2.6024645131680124, -1.9577236205136687e-5},
        {298.15, -2.4808901183401524, -0.03966418697871293},
        {328.15, -2.573382762360055, -0.011706918067225952},
        {353.15, -2.559338291169346, -0.022658115924079264},
        {373.15, -2.5928886682787713, -0.007167049761486513}};
    Mineral[] minerals = {Mineral.AMORPHOUS, Mineral.CHALCEDONY, Mineral.QUARTZ};
    for (int r = 0; r < reference.length; r++) {
      double[] point = reference[r];
      for (Mineral mineral : minerals) {
        double logK = SilicaScaleSaturation.log10DissolutionConstantAtOneAtmosphere(mineral, point[0]);
        double si = SilicaScaleSaturation.saturationIndex(point[1], point[2], logK);
        String key = "silica[row" + r + "," + mineral + "," + point[0] + "]";
        row(key + ".logK", logK);
        row(key + ".si", si);
      }
    }
    row("silica.identity", SilicaScaleSaturation.saturationIndex(-3.0, -0.1, -3.0));
    row("silica.absent", SilicaScaleSaturation.saturationIndex(Double.NEGATIVE_INFINITY, 0.0, -3.0));
    guard("silica.nan_silica", () -> SilicaScaleSaturation.saturationIndex(Double.NaN, 0, -3));
    guard("silica.neg_inf_water",
        () -> SilicaScaleSaturation.saturationIndex(-3, Double.NEGATIVE_INFINITY, -3));
    guard("silica.pos_inf_logk",
        () -> SilicaScaleSaturation.saturationIndex(-3, 0, Double.POSITIVE_INFINITY));
    guard("silica.temperature_400",
        () -> SilicaScaleSaturation.log10DissolutionConstantAtOneAtmosphere(Mineral.AMORPHOUS, 400));
  }

  // ─── naphthenate ──────────────────────────────────────────────────────────

  private static NaphthenatePrecipitationModel referenceCase() {
    NaphthenatePrecipitationModel model = new NaphthenatePrecipitationModel();
    model.setWaterCut(0.5);
    model.setOilDensity(850.0);
    model.setTotalAcidNumber(1.0);
    model.setAcidMolarMass(300.0);
    model.setArnConcentration(10.0);
    model.setWaterComposition(1000.0, 10000.0, 500.0);
    model.setTemperature(333.15);
    return model;
  }

  private static void np(String label, NaphthenatePrecipitationModel model) {
    model.run();
    String p = "np[" + label + "].";
    row(p + "waterPH", model.getWaterPH());
    row(p + "waterPHBeforePrecipitation", model.getWaterPHBeforePrecipitation());
    row(p + "ionicStrength", model.getIonicStrength());
    row(p + "calciumSoapSaturationRatio", model.getCalciumSoapSaturationRatio());
    row(p + "arnSaturationRatio", model.getArnSaturationRatio());
    row(p + "equilibriumCalciumSoapSaturationRatio",
        model.getEquilibriumCalciumSoapSaturationRatio());
    row(p + "equilibriumArnSaturationRatio", model.getEquilibriumArnSaturationRatio());
    row(p + "calciumSoapOnsetPH", model.calculateCalciumSoapOnsetPH());
    row(p + "arnOnsetPH", model.calculateArnOnsetPH());
    row(p + "precipitatedCalciumSoap", model.getPrecipitatedCalciumSoap());
    row(p + "precipitatedArnNaphthenate", model.getPrecipitatedArnNaphthenate());
    row(p + "precipitatedArnFraction", model.getPrecipitatedArnFraction());
    row(p + "precipitatedAcidFraction", model.getPrecipitatedAcidFraction());
    row(p + "aqueousOrganicAcid", model.getAqueousOrganicAcidConcentration());
    row(p + "freeCalcium", model.getFreeCalciumConcentration());
    row(p + "risk", model.getRisk().name());
    row(p + "warnings", model.getWarnings().toString());
  }

  private static void naphthenate() {
    System.out.println("# --- NaphthenatePrecipitationModel ---");
    for (double pH = 5.0; pH <= 9.01; pH += 0.5) {
      NaphthenatePrecipitationModel model = referenceCase();
      model.setWaterPH(pH);
      np("pH_" + pH, model);
    }
    double arnOnset = referenceCase().calculateArnOnsetPH();
    double soapOnset = referenceCase().calculateCalciumSoapOnsetPH();
    row("np.onsets.arn", arnOnset);
    row("np.onsets.soap", soapOnset);
    for (double pH : new double[] {arnOnset - 1.0, arnOnset - 0.2, arnOnset + 0.5, soapOnset + 0.5}) {
      NaphthenatePrecipitationModel model = referenceCase();
      if (pH == soapOnset + 0.5) {
        model.setArnConcentration(0.0);
      }
      model.setWaterPH(pH);
      np("probe_" + pH, model);
    }
    for (double pressure : new double[] {20.0, 1.0, 0.05}) {
      NaphthenatePrecipitationModel model = referenceCase();
      model.setCO2PartialPressure(pressure);
      np("co2_" + pressure, model);
    }
    NaphthenatePrecipitationModel acidFree = referenceCase();
    acidFree.setTotalAcidNumber(0.0);
    acidFree.setArnConcentration(0.0);
    acidFree.setCO2PartialPressure(0.05);
    np("co2_0.05_acid_free", acidFree);
    NaphthenatePrecipitationModel limited = referenceCase();
    limited.setWaterCut(0.01);
    limited.setWaterComposition(100.0, 10000.0, 500.0);
    limited.setTotalAcidNumber(5.0);
    limited.setArnConcentration(20.0);
    limited.setWaterPH(9.0);
    np("calcium_limited", limited);
    np("defaults", new NaphthenatePrecipitationModel());
    guard("np.nan_tan", () -> {
      NaphthenatePrecipitationModel model = referenceCase();
      model.setTotalAcidNumber(Double.NaN);
      model.setWaterPH(7.0);
      model.run();
    });
    guard("np.negative_density", () -> {
      NaphthenatePrecipitationModel model = referenceCase();
      model.setOilDensity(-1.0);
      model.run();
    });
    guard("np.water_cut_one", () -> referenceCase().setWaterCut(1.0));
    guard("np.result_before_run", () -> referenceCase().getWaterPH());
    guard("np.nan_ph", () -> {
      NaphthenatePrecipitationModel model = referenceCase();
      model.setWaterPH(Double.NaN);
      model.run();
    });
  }

  // ─── fitting ──────────────────────────────────────────────────────────────

  private static NaphthenatePrecipitationModel startingPoint(NaphthenatePrecipitationModel experiment) {
    NaphthenatePrecipitationModel start = experiment.copy();
    start.setParameter(NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP, 10.0);
    start.setParameter(NaphthenatePrecipitationModel.Parameter.LOG_PARTITION_COEFFICIENT, 4.0);
    start.setParameter(NaphthenatePrecipitationModel.Parameter.PK_ARN, 14.4);
    return start;
  }

  private static void fitting() {
    System.out.println("# --- NaphthenateModelFitting ---");
    NaphthenatePrecipitationModel truth = referenceCase();
    truth.setParameter(NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP, 9.3);
    truth.setParameter(NaphthenatePrecipitationModel.Parameter.LOG_PARTITION_COEFFICIENT, 3.6);
    truth.setParameter(NaphthenatePrecipitationModel.Parameter.PK_ARN, 13.6);

    NaphthenateModelFitting fit = new NaphthenateModelFitting();
    for (double pH = 6.0; pH <= 10.01; pH += 1.0) {
      NaphthenatePrecipitationModel experiment = truth.copy();
      experiment.setWaterComposition(0.0, 10000.0, 500.0);
      experiment.setArnConcentration(0.0);
      experiment.setWaterPH(pH);
      experiment.run();
      fit.addObservation(startingPoint(experiment),
          NaphthenateModelFitting.ObservationType.AQUEOUS_ORGANIC_ACID,
          experiment.getAqueousOrganicAcidConcentration(),
          0.02 * experiment.getAqueousOrganicAcidConcentration());
    }
    for (double pH = 7.5; pH <= 9.01; pH += 0.5) {
      NaphthenatePrecipitationModel experiment = truth.copy();
      experiment.setWaterPH(pH);
      experiment.run();
      fit.addObservation(startingPoint(experiment),
          NaphthenateModelFitting.ObservationType.PRECIPITATED_CALCIUM_SOAP,
          experiment.getPrecipitatedCalciumSoap(), 0.05);
    }
    NaphthenatePrecipitationModel onset = truth.copy();
    fit.addObservation(startingPoint(onset), NaphthenateModelFitting.ObservationType.ARN_ONSET_PH,
        onset.calculateArnOnsetPH(), 0.05);
    fit.addFitParameter(NaphthenatePrecipitationModel.Parameter.LOG_PARTITION_COEFFICIENT);
    fit.addFitParameter(NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP);
    fit.addFitParameter(NaphthenatePrecipitationModel.Parameter.PK_ARN);
    boolean solved = fit.solve();
    row("fit.recovery.converged", solved ? 1.0 : 0.0);
    if (solved) {
      row("fit.recovery.logP", fit.getFittedValue(
          NaphthenatePrecipitationModel.Parameter.LOG_PARTITION_COEFFICIENT));
      row("fit.recovery.pKsp", fit.getFittedValue(
          NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP));
      row("fit.recovery.pKArn",
          fit.getFittedValue(NaphthenatePrecipitationModel.Parameter.PK_ARN));
      row("fit.recovery.logP.error", fit.getStandardError(
          NaphthenatePrecipitationModel.Parameter.LOG_PARTITION_COEFFICIENT));
      row("fit.recovery.pKsp.error", fit.getStandardError(
          NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP));
      row("fit.recovery.pKArn.error",
          fit.getStandardError(NaphthenatePrecipitationModel.Parameter.PK_ARN));
      row("fit.recovery.chiSquare", fit.getChiSquare());
      row("fit.recovery.rms", fit.getRootMeanSquareWeightedResidual());
      row("fit.recovery.observations", fit.getNumberOfObservations());
      double[] calculated = fit.getCalculatedValues();
      for (int i = 0; i < calculated.length; i++) {
        row("fit.recovery.calculated[" + i + "]", calculated[i]);
      }
      row("fit.recovery.toMap", fit.toMap().toString());
      NaphthenatePrecipitationModel calibrated = referenceCase();
      fit.applyTo(calibrated);
      row("fit.recovery.applied_arn_onset", calibrated.calculateArnOnsetPH());
      row("fit.recovery.applied_soap_onset", calibrated.calculateCalciumSoapOnsetPH());
    }

    NaphthenatePrecipitationModel lowAcid = referenceCase();
    lowAcid.setTotalAcidNumber(0.01);
    lowAcid.setArnConcentration(0.0);
    row("fit.unreached.raw_onset", lowAcid.calculateCalciumSoapOnsetPH());
    NaphthenateModelFitting unreached = new NaphthenateModelFitting();
    unreached.addObservation(lowAcid, NaphthenateModelFitting.ObservationType.CALCIUM_SOAP_ONSET_PH,
        9.0, 0.1);
    unreached.addFitParameter(NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP);
    boolean unreachedSolved = unreached.solve();
    row("fit.unreached.converged", unreachedSolved ? 1.0 : 0.0);
    if (unreachedSolved) {
      row("fit.unreached.calculated", unreached.getCalculatedValues()[0]);
      row("fit.unreached.pKsp",
          unreached.getFittedValue(NaphthenatePrecipitationModel.Parameter.PKSP_CALCIUM_SOAP));
    }

    NaphthenateModelFitting impossible = new NaphthenateModelFitting();
    impossible.addObservation(lowAcid, NaphthenateModelFitting.ObservationType.ARN_ONSET_PH, 6.0,
        0.1);
    impossible.addFitParameter(NaphthenatePrecipitationModel.Parameter.PK_ARN);
    boolean impossibleSolved = impossible.solve();
    row("fit.impossible.converged", impossibleSolved ? 1.0 : 0.0);
    guard("fit.impossible.apply", () -> impossible.applyTo(referenceCase()));

    guard("fit.no_parameters", () -> new NaphthenateModelFitting().solve());
    NaphthenateModelFitting noData = new NaphthenateModelFitting();
    noData.addFitParameter(NaphthenatePrecipitationModel.Parameter.PK_ARN);
    guard("fit.no_observations", noData::solve);
    guard("fit.zero_sigma", () -> new NaphthenateModelFitting().addObservation(referenceCase(),
        NaphthenateModelFitting.ObservationType.ARN_ONSET_PH, 6.0, 0.0));
  }

  // ─── asphaltene ───────────────────────────────────────────────────────────

  private static final double ASPH_T = 363.15;

  private static SystemInterface fluid(double condensate) {
    SystemInterface s = new SystemSrkEos(ASPH_T, 300.0);
    String[] names = {"methane", "ethane", "propane", "n-butane", "n-hexane"};
    double[] host = {30, 7, 5, 3, 3};
    double[] cond = {72, 9, 6, 3, 2};
    for (int i = 0; i < names.length; i++) {
      s.addComponent(names[i], (1 - condensate) * host[i] + condensate * cond[i]);
    }
    s.addTBPfraction("C10", (1 - condensate) * 15 + condensate * 2, 0.14, 0.79);
    s.addTBPfraction("C20", (1 - condensate) * 15 + 1e-6, 0.28, 0.86);
    s.addTBPfraction("C40", (1 - condensate) * 12 + 1e-6, 0.56, 0.93);
    s.addTBPfraction("Asphaltene", (1 - condensate) * 0.3, 1.0, 1.15, 1015.0, 15.7, 1.5);
    s.setMixingRule("classic");
    return s;
  }

  private static SystemInterface fluidPr(double condensate) {
    SystemInterface s = new SystemPrEos(ASPH_T, 300.0);
    String[] names = {"methane", "ethane", "propane", "n-butane", "n-hexane"};
    double[] host = {30, 7, 5, 3, 3};
    double[] cond = {72, 9, 6, 3, 2};
    for (int i = 0; i < names.length; i++) {
      s.addComponent(names[i], (1 - condensate) * host[i] + condensate * cond[i]);
    }
    s.addTBPfraction("C10", (1 - condensate) * 15 + condensate * 2, 0.14, 0.79);
    s.addTBPfraction("C20", (1 - condensate) * 15 + 1e-6, 0.28, 0.86);
    s.addTBPfraction("C40", (1 - condensate) * 12 + 1e-6, 0.56, 0.93);
    s.addTBPfraction("Asphaltene", (1 - condensate) * 0.3, 1.0, 1.15, 1015.0, 15.7, 1.5);
    s.setMixingRule("classic");
    return s;
  }

  private static void card(String label, SystemInterface s) {
    PhaseInterface phase = s.getPhase(0);
    for (int i = 0; i < phase.getNumberOfComponents(); i++) {
      ComponentInterface c = phase.getComponent(i);
      String p = "card[" + label + "," + i + "].";
      row(p + "name", c.getComponentName());
      row(p + "moles", c.getNumberOfmoles());
      row(p + "molar_mass_kgmol", c.getMolarMass());
      row(p + "normal_density_gcm3", c.getNormalLiquidDensity());
      row(p + "tc_K", c.getTC());
      row(p + "pc_bara", c.getPC());
      row(p + "omega", c.getAcentricFactor());
      row(p + "attractive_m",
          c.getAttractiveTerm() == null ? Double.NaN : c.getAttractiveTerm().getm());
    }
  }

  private static AsphalteneSolidModel calibratedHost() {
    AsphalteneSolidModel model = new AsphalteneSolidModel(fluid(0.0));
    model.calibrate(ASPH_T, 250.0);
    return model;
  }

  private static void asphInfo(String label, AsphalteneSolidModel model) {
    String p = "asph[" + label + "].";
    row(p + "name", model.getAsphalteneName());
    row(p + "solid_molar_volume", model.getSolidMolarVolume());
    row(p + "solid_enthalpy", model.getSolidEnthalpy());
    row(p + "reference_temperature", model.getReferenceTemperature());
    row(p + "reference_pressure", model.getReferencePressure());
    row(p + "kij_exponent", model.getKijExponent());
    row(p + "calibrated", model.isCalibrated() ? 1.0 : 0.0);
  }

  private static void asphState(String label, AsphalteneSolidModel model, SystemInterface f,
      double temperature, double pressure) {
    String p = "state[" + label + "].";
    try {
      row(p + "lnFL", model.lnAsphalteneFugacity(f, temperature, pressure));
      row(p + "lnFS", model.lnSolidFugacity(temperature, pressure));
      row(p + "supersaturation", model.supersaturation(f, temperature, pressure));
      row(p + "precipitated_fraction", model.precipitatedFraction(f, temperature, pressure));
      row(p + "liquid_split", model.isAsphalteneLiquidSplitDetected() ? 1.0 : 0.0);
    } catch (RuntimeException failure) {
      System.out.println(p + "failure = " + failure.getClass().getSimpleName() + ":"
          + failure.getMessage());
    }
  }

  private static void asphTrace(String label, AsphalteneSolidModel model, SystemInterface f,
      double temperature, double pressure) {
    String p = "trace[" + label + "].";
    try {
      SystemInterface work = f.clone();
      model.applyInteractionParameters(work);
      work.setTemperature(temperature);
      work.setPressure(pressure);
      new ThermodynamicOperations(work).TPflash();
      work.init(1);
      String name = model.getAsphalteneName();
      int phases = work.getNumberOfPhases();
      row(p + "phases", phases);
      for (int i = 0; i < phases; i++) {
        PhaseInterface phase = work.getPhase(i);
        ComponentInterface c = phase.getComponent(name);
        row(p + "phase" + i + ".type", phase.getPhaseTypeName());
        row(p + "phase" + i + ".beta", phase.getBeta());
        row(p + "phase" + i + ".x_asph", c.getx());
        row(p + "phase" + i + ".phi_asph", c.getFugacityCoefficient());
      }
    } catch (RuntimeException failure) {
      System.out.println(p + "failure = " + failure.getClass().getSimpleName() + ":"
          + failure.getMessage());
    }
  }

  private static void asphaltene() {
    System.out.println("# --- AsphalteneSolidModel ---");
    card("host", fluid(0.0));
    card("blend_0.1", fluid(0.1));
    card("blend_0.2", fluid(0.2));
    card("blend_0.3", fluid(0.3));
    card("host_pr", fluidPr(0.0));

    AsphalteneSolidModel model = calibratedHost();
    asphInfo("host", model);
    row("asph.host.supersaturation_anchor", model.supersaturation(ASPH_T, 250.0));
    asphTrace("anchor", model, fluid(0.0), ASPH_T, 250.0);
    asphTrace("below", model, fluid(0.0), ASPH_T, 200.0);
    asphState("anchor", model, fluid(0.0), ASPH_T, 250.0);
    asphState("at_260", model, fluid(0.0), ASPH_T, 260.0);
    asphState("at_240", model, fluid(0.0), ASPH_T, 240.0);
    asphState("at_200", model, fluid(0.0), ASPH_T, 200.0);
    for (String name : new String[] {"methane", "n-hexane", "C40_PC"}) {
      row("asph.host.kij." + name, model.getInteractionParameter(name));
    }
    AsphalteneSolidModel.OnsetResult hostOnset = model.onsetPressures(ASPH_T, 500.0, 20.0, 10.0);
    row("asph.host.onset.upper", hostOnset.getUpperOnsetPressure());
    row("asph.host.onset.lower", hostOnset.getLowerOnsetPressure());
    row("asph.host.onset.unstable", hostOnset.isUnstableAtMaximumPressure() ? 1.0 : 0.0);
    row("asph.blend10.onset", model.onsetPressures(fluid(0.1), ASPH_T, 600.0, 20.0, 10.0)
        .getUpperOnsetPressure());
    row("asph.blend30.onset", model.onsetPressures(fluid(0.3), ASPH_T, 600.0, 20.0, 10.0)
        .getUpperOnsetPressure());

    SystemInterface host = fluid(0.0);
    host.setPressure(200.0);
    try {
      new ThermodynamicOperations(host).bubblePointPressureFlash(false);
      row("asph.host.bubble_pressure", host.getPressure());
    } catch (Exception failure) {
      System.out.println(
          "asph.host.bubble_pressure = failed:" + failure.getClass().getSimpleName());
    }
    AsphalteneSolidModel lower = calibratedHost();
    lower.calibrateLowerOnset(80.0);
    asphInfo("lower_onset", lower);
    AsphalteneSolidModel.OnsetResult envelope = lower.onsetPressures(ASPH_T, 500.0, 20.0, 5.0);
    row("asph.lower.upper", envelope.getUpperOnsetPressure());
    row("asph.lower.lower", envelope.getLowerOnsetPressure());

    AsphalteneSolidModel second = calibratedHost();
    second.calibrateTemperature(ASPH_T + 30.0, 220.0);
    asphInfo("second_temperature", second);
    row("asph.second.onset_at_t2",
        second.onsetPressures(ASPH_T + 30.0, 500.0, 20.0, 5.0).getUpperOnsetPressure());
    row("asph.second.onset_at_t1",
        second.onsetPressures(ASPH_T, 500.0, 20.0, 5.0).getUpperOnsetPressure());

    AsphalteneSolidModel reference = new AsphalteneSolidModel(fluid(0.0));
    reference.setKijExponent(1.6);
    reference.calibrate(ASPH_T, 250.0);
    double measured = reference.onsetPressures(fluid(0.2), ASPH_T, 600.0, 20.0, 5.0)
        .getUpperOnsetPressure();
    row("asph.exponent.measured_onset", measured);
    AsphalteneSolidModel fitted = calibratedHost();
    row("asph.exponent.fitted",
        fitted.fitKijExponent(fluid(0.2), ASPH_T, measured, 600.0, 20.0));
    row("asph.exponent.onset_after",
        fitted.onsetPressures(ASPH_T, 500.0, 20.0, 10.0).getUpperOnsetPressure());

    AsphalteneSolidModel pr = new AsphalteneSolidModel(fluidPr(0.0));
    pr.calibrate(ASPH_T, 250.0);
    asphInfo("host_pr", pr);
    asphTrace("pr_anchor", pr, fluidPr(0.0), ASPH_T, 250.0);
    asphState("pr_at_200", pr, fluidPr(0.0), ASPH_T, 200.0);
    row("asph.pr.onset",
        pr.onsetPressures(fluidPr(0.0), ASPH_T, 500.0, 20.0, 10.0).getUpperOnsetPressure());

    SystemInterface db = new SystemSrkEos(ASPH_T, 100.0);
    db.addComponent("methane", 1.0);
    db.addComponent("asphaltene", 0.01);
    db.setMixingRule("classic");
    AsphalteneSolidModel database = new AsphalteneSolidModel(db);
    asphInfo("database", database);

    guard("asph.no_asphaltene", () -> {
      SystemInterface none = new SystemSrkEos(ASPH_T, 10.0);
      none.addComponent("methane", 1.0);
      none.setMixingRule("classic");
      new AsphalteneSolidModel(none);
    });
    guard("asph.uncalibrated_onset", () -> {
      AsphalteneSolidModel fresh = new AsphalteneSolidModel(fluid(0.0));
      fresh.onsetPressures(ASPH_T, 500.0, 20.0, 10.0);
    });
    AsphalteneSolidModel guardModel = calibratedHost();
    guard("asph.lower_above_reference", () -> guardModel.calibrateLowerOnset(300.0));
    guard("asph.second_same_temperature", () -> guardModel.calibrateTemperature(ASPH_T, 240.0));
    guard("asph.exponent_on_calibration_fluid", () -> guardModel.fitKijExponent(fluid(0.0),
        ASPH_T, 250.0, 600.0, 20.0));
  }

  public static void main(String[] args) {
    System.out.println("pvtsimulation/flowassurance solids at 0e34f48d");
    silica();
    naphthenate();
    fitting();
    asphaltene();
  }
}

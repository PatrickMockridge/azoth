import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import neqsim.thermo.util.mineral.MineralH2SBuffers;
import neqsim.thermo.util.mineral.MineralMercuryBuffers;
import neqsim.thermo.util.mineral.SolidGasReactionEquilibrium;
import neqsim.thermo.util.mineral.StandardStateSpecies;
import neqsim.thermo.util.steam.Iapws_if97;

// `StandardStateSpecies`, `SolidGasReactionEquilibrium`, `MineralH2SBuffers` and
// `MineralMercuryBuffers`: the 15 species data sets, both buffer catalogues, and every
// scalar state the reaction and buffer arithmetic produces. No fluid is built; the two
// reservoir estimators are the classes' only fluid-coupled members and are not probed.
//
//     cd validation/neqsim
//     ../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar MineralProbe.java
//     ../../tools/gated.sh java -cp .:neqsim-588eeac.jar MineralProbe \
//         > captures/mineral_probe.tsv
//
// Keys are dot-qualified, values one per line. A state the class throws on is
// `REFUSED` with its message; a state it computes with NaN or an infinity is printed as
// the class answers it.

public final class MineralProbe {
  private MineralProbe() {}

  private interface Call {
    double evaluate();
  }

  private static void print(String key, Call call) {
    try {
      System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, call.evaluate());
    } catch (RuntimeException error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s%n", key, error.getMessage());
    }
  }

  private static void printText(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void printFlag(String key, boolean value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }

  private static void attempt(String key, Runnable call) {
    try {
      call.run();
    } catch (RuntimeException error) {
      System.out.printf(Locale.ROOT, "%s\tREFUSED\t%s%n", key, error.getMessage());
    }
  }

  private static String slug(String text) {
    return text.replace(' ', '_').replace('/', '_');
  }

  private static String number(double value) {
    return String.format(Locale.ROOT, "%.10g", value);
  }

  private static String join(List<String> values) {
    StringBuilder out = new StringBuilder();
    for (String value : values) {
      if (out.length() > 0) {
        out.append(',');
      }
      out.append(value);
    }
    return out.toString();
  }

  private static Map<String, StandardStateSpecies> species() {
    Map<String, StandardStateSpecies> out = new LinkedHashMap<>();
    out.put("troilite", StandardStateSpecies.troilite());
    out.put("siderite", StandardStateSpecies.siderite());
    out.put("water", StandardStateSpecies.liquidWater());
    out.put("CO2", StandardStateSpecies.carbonDioxideGas());
    out.put("H2S", StandardStateSpecies.hydrogenSulfideGas());
    out.put("pyrite", StandardStateSpecies.pyrite());
    out.put("magnetite", StandardStateSpecies.magnetite());
    out.put("calcite", StandardStateSpecies.calcite());
    out.put("anhydrite", StandardStateSpecies.anhydrite());
    out.put("methane", StandardStateSpecies.methaneGas());
    out.put("hydrogen", StandardStateSpecies.hydrogenGas());
    out.put("mercury", StandardStateSpecies.mercuryGas());
    out.put("liquid mercury", StandardStateSpecies.liquidMercury());
    out.put("cinnabar", StandardStateSpecies.cinnabar());
    out.put("metacinnabar", StandardStateSpecies.metacinnabar());
    return out;
  }

  private static void speciesState(
      String key, StandardStateSpecies species, double temperature, double pressure) {
    print(key + ".cp", () -> species.getHeatCapacity(temperature));
    print(key + ".dh", () -> species.getEnthalpyChange(temperature));
    print(key + ".s", () -> species.getEntropy(temperature));
    print(key + ".g", () -> species.getApparentGibbsEnergy(temperature));
    print(key + ".pi", () -> species.getPressureIntegral(temperature, pressure));
    printFlag(key + ".within", species.isWithinDataRange(temperature));
    printFlag(key + ".meta", species.usesMetastableLiquidReference(temperature));
  }

  private static void speciesSection() {
    Map<String, StandardStateSpecies> all = species();
    for (Map.Entry<String, StandardStateSpecies> entry : all.entrySet()) {
      String key = "ss." + slug(entry.getKey());
      StandardStateSpecies s = entry.getValue();
      printText(key + ".data.name", s.getName());
      printText(key + ".data.phase", s.getPhase().name().toLowerCase(Locale.ROOT));
      printText(
          key + ".data.pressure_model",
          s.getPressureModel().name().toLowerCase(Locale.ROOT));
      print(key + ".data.min_t", s::getMinimumTemperature);
      print(key + ".data.max_t", s::getMaximumTemperature);
      print(key + ".data.dhf298", s::getFormationEnthalpy298);
      print(key + ".data.s298", s::getEntropy298);
      print(key + ".data.dhf_unc", s::getFormationEnthalpyUncertainty);
      print(key + ".data.s_unc", s::getEntropyUncertainty);
      printText(key + ".data.source", s.getSource());
      for (Map.Entry<String, Double> element : s.getElements().entrySet()) {
        print(key + ".data.element." + element.getKey(), element.getValue()::doubleValue);
      }
      double[] temperatures = {
        298.15, 350.0, 500.0, 700.0, 250.0, s.getMaximumTemperature() + 10.0
      };
      for (double t : temperatures) {
        speciesState(key + ".T" + number(t) + ".P1", s, t, 1.0);
      }
      for (double p : new double[] {100.0, 500.0}) {
        print(
            key + ".T298.15.P" + number(p) + ".pi", () -> s.getPressureIntegral(298.15, p));
      }
    }

    StandardStateSpecies troilite = all.get("troilite");
    for (double t : new double[] {411.0, 411.0001, 598.0, 598.0001}) {
      speciesState("ss.troilite.boundary.T" + number(t) + ".P1", troilite, t, 1.0);
    }
    StandardStateSpecies pyrite = all.get("pyrite");
    for (double t : new double[] {297.6, 297.7}) {
      speciesState("ss.pyrite.edge.T" + number(t) + ".P1", pyrite, t, 1.0);
    }
    StandardStateSpecies water = all.get("water");
    print("ss.water.tsat_1bar", () -> Iapws_if97.tsat_p(0.1));
    for (double t : new double[] {372.0, 372.7559, 372.7559 + 1.0e-6, 373.15, 400.0}) {
      speciesState("ss.water.meta.T" + number(t) + ".P1", water, t, 1.0);
    }
    for (double t : new double[] {500.4, 500.6}) {
      speciesState("ss.water.edge.T" + number(t) + ".P1", water, t, 1.0);
    }
    print("ss.water.T400.P100.pi", () -> water.getPressureIntegral(400.0, 100.0));
    print("ss.water.T400.P500.pi", () -> water.getPressureIntegral(400.0, 500.0));

    print("ss.troilite.T0.s", () -> troilite.getEntropy(0.0));
    print("ss.troilite.T0.g", () -> troilite.getApparentGibbsEnergy(0.0));
    print("ss.troilite.P0.pi", () -> troilite.getPressureIntegral(298.15, 0.0));
    print("ss.water.P0.pi", () -> water.getPressureIntegral(298.15, 0.0));
    print("ss.troilite.Pm1.pi", () -> troilite.getPressureIntegral(298.15, -1.0));
    print("ss.water.Pm1.pi", () -> water.getPressureIntegral(298.15, -1.0));
  }

  private static void catalogue(
      String family, Map<String, SolidGasReactionEquilibrium> reactions) {
    StringBuilder keys = new StringBuilder();
    for (String key : reactions.keySet()) {
      if (keys.length() > 0) {
        keys.append(',');
      }
      keys.append(key);
    }
    printText(family + ".catalog.keys", keys.toString());
    for (Map.Entry<String, SolidGasReactionEquilibrium> entry : reactions.entrySet()) {
      String key = family + ".reaction." + slug(entry.getKey());
      SolidGasReactionEquilibrium reaction = entry.getValue();
      printText(key + ".name", reaction.getName());
      print(key + ".gas_mole_change", reaction::getGasMoleChange);
      printText(key + ".gases", join(reaction.getGasSpeciesNames()));
      for (StandardStateSpecies s : reaction.getSpecies()) {
        String name = s.getName();
        String speciesKey = key + ".species." + slug(name);
        print(speciesKey + ".coefficient", () -> reaction.getCoefficient(name));
        printText(speciesKey + ".phase", s.getPhase().name().toLowerCase(Locale.ROOT));
        for (Map.Entry<String, Double> element : s.getElements().entrySet()) {
          print(
              speciesKey + ".element." + element.getKey(),
              element.getValue()::doubleValue);
        }
      }
    }
  }

  private static boolean anyMetastable(
      SolidGasReactionEquilibrium reaction, double temperature) {
    for (StandardStateSpecies s : reaction.getSpecies()) {
      if (s.usesMetastableLiquidReference(temperature)) {
        return true;
      }
    }
    return false;
  }

  private static void reactionState(
      String key, SolidGasReactionEquilibrium reaction, double temperature, double pressure) {
    print(key + ".lnk", () -> reaction.getLnK(temperature));
    print(key + ".log10k", () -> reaction.getLog10K(temperature));
    print(key + ".log10k_unc", () -> reaction.getLog10KUncertainty(temperature));
    print(key + ".dg", () -> reaction.getStandardGibbsEnergyOfReaction(temperature));
    print(key + ".dh", () -> reaction.getStandardEnthalpyOfReaction(temperature));
    print(key + ".ds", () -> reaction.getStandardEntropyOfReaction(temperature));
    print(key + ".cpc", () -> reaction.getCondensedPressureCorrection(temperature, pressure));
    print(
        key + ".lnq",
        () -> reaction.getLnEquilibriumGasFugacityQuotient(temperature, pressure));
    printFlag(key + ".within", reaction.isWithinDataRange(temperature));
    printFlag(key + ".meta", anyMetastable(reaction, temperature));
    printText(key + ".without_uncertainty", join(reaction.getSpeciesWithoutUncertainty()));
  }

  private static void reactionSection() {
    Map<String, SolidGasReactionEquilibrium> h2s = MineralH2SBuffers.all();
    Map<String, SolidGasReactionEquilibrium> mercury = MineralMercuryBuffers.all();
    catalogue("h2s", h2s);
    catalogue("hg", mercury);
    for (Map.Entry<String, SolidGasReactionEquilibrium> entry : h2s.entrySet()) {
      for (double t : new double[] {298.15, 400.0, 500.0}) {
        for (double p : new double[] {1.0, 100.0, 500.0}) {
          reactionState(
              "h2s.state." + slug(entry.getKey()) + ".T" + number(t) + ".P" + number(p),
              entry.getValue(),
              t,
              p);
        }
      }
    }
    for (Map.Entry<String, SolidGasReactionEquilibrium> entry : mercury.entrySet()) {
      for (double t : new double[] {298.15, 400.0, 500.0}) {
        for (double p : new double[] {1.0, 100.0, 500.0}) {
          reactionState(
              "hg.state." + slug(entry.getKey()) + ".T" + number(t) + ".P" + number(p),
              entry.getValue(),
              t,
              p);
        }
      }
    }
  }

  private static Map<String, Double> baseFugacities() {
    Map<String, Double> out = new LinkedHashMap<>();
    out.put("methane", 10.0);
    out.put("CO2", 1.0);
    out.put("H2S", 0.1);
    out.put("hydrogen", 1.0);
    return out;
  }

  private static Map<String, Double> baseActivities() {
    Map<String, Double> out = new LinkedHashMap<>();
    out.put("water", 0.95);
    out.put("siderite", 0.38);
    return out;
  }

  private static Map<String, Double> otherFugacities(
      SolidGasReactionEquilibrium reaction, String target, Map<String, Double> base) {
    Map<String, Double> out = new LinkedHashMap<>();
    for (String gas : reaction.getGasSpeciesNames()) {
      if (!gas.equals(target)) {
        out.put(gas, base.get(gas));
      }
    }
    return out;
  }

  private static void applyActivities(
      SolidGasReactionEquilibrium reaction, Map<String, Double> activities) {
    for (Map.Entry<String, Double> entry : activities.entrySet()) {
      for (StandardStateSpecies s : reaction.getSpecies()) {
        if (s.getName().equals(entry.getKey())
            && s.getPhase() != StandardStateSpecies.Phase.IDEAL_GAS) {
          reaction.setActivity(entry.getKey(), entry.getValue());
        }
      }
    }
  }

  private static void bufferState(
      String key,
      SolidGasReactionEquilibrium reaction,
      String target,
      Map<String, Double> fugacities,
      double temperature,
      double pressure,
      boolean mercuryFamily) {
    Map<String, Double> others = otherFugacities(reaction, target, fugacities);
    print(
        key + ".lnf",
        () -> reaction.getLnEquilibriumGasFugacity(target, others, temperature, pressure));
    print(
        key + ".f",
        () ->
            Math.exp(
                reaction.getLnEquilibriumGasFugacity(target, others, temperature, pressure)));
    print(
        key + ".enthalpy_per_mol",
        () ->
            mercuryFamily
                ? MineralMercuryBuffers.enthalpyPerMoleMercury(reaction, temperature)
                : MineralH2SBuffers.enthalpyPerMoleH2S(reaction, temperature));
    printFlag(key + ".within", reaction.isWithinDataRange(temperature));
    printFlag(key + ".meta", anyMetastable(reaction, temperature));
    printFlag(key + ".uncertainty_complete", reaction.getSpeciesWithoutUncertainty().isEmpty());
  }

  private static void bufferSection() {
    Map<String, Double> fugacities = baseFugacities();
    Map<String, Double> activities = baseActivities();

    Map<String, SolidGasReactionEquilibrium> h2s = MineralH2SBuffers.all();
    for (Map.Entry<String, SolidGasReactionEquilibrium> entry : h2s.entrySet()) {
      SolidGasReactionEquilibrium reaction = entry.getValue();
      applyActivities(reaction, activities);
      bufferState(
          "h2s.buffer." + slug(entry.getKey()) + ".base",
          reaction,
          "H2S",
          fugacities,
          400.0,
          100.0,
          false);
    }

    Map<String, SolidGasReactionEquilibrium> mercury = MineralMercuryBuffers.all();
    for (Map.Entry<String, SolidGasReactionEquilibrium> entry : mercury.entrySet()) {
      SolidGasReactionEquilibrium reaction = entry.getValue();
      applyActivities(reaction, activities);
      bufferState(
          "hg.buffer." + slug(entry.getKey()) + ".base",
          reaction,
          "mercury",
          fugacities,
          400.0,
          100.0,
          true);
    }
    for (double t : new double[] {298.15, 400.0, 630.0, 650.0}) {
      print("hg.vapour_pressure.T" + number(t), () -> MineralMercuryBuffers.mercuryVapourPressure(t));
    }

    SolidGasReactionEquilibrium pyrrhotiteSiderite = h2s.get("pyrrhotite-siderite");
    Map<String, Double> co2Only = new LinkedHashMap<>();
    co2Only.put("CO2", 1.0);
    bufferState(
        "h2s.conditional.pyrrhotite-siderite.co2",
        pyrrhotiteSiderite,
        "H2S",
        co2Only,
        400.0,
        100.0,
        false);

    SolidGasReactionEquilibrium anhydrite = h2s.get("anhydrite-TSR");
    Map<String, Double> methaneOnly = new LinkedHashMap<>();
    methaneOnly.put("methane", 10.0);
    bufferState(
        "h2s.conditional.anhydrite-TSR.methane",
        anhydrite,
        "H2S",
        methaneOnly,
        400.0,
        100.0,
        false);
    Map<String, Double> anhydriteActivities = new LinkedHashMap<>();
    anhydriteActivities.put("water", 0.90);
    applyActivities(anhydrite, anhydriteActivities);
    bufferState(
        "h2s.activity.anhydrite-TSR.water_0.90",
        anhydrite,
        "H2S",
        methaneOnly,
        400.0,
        100.0,
        false);

    Map<String, Double> pyriteSideriteActivities = new LinkedHashMap<>();
    pyriteSideriteActivities.put("water", 0.90);
    pyriteSideriteActivities.put("siderite", 0.50);
    SolidGasReactionEquilibrium pyriteSiderite = h2s.get("pyrite-siderite");
    applyActivities(pyriteSiderite, pyriteSideriteActivities);
    bufferState(
        "h2s.activity.pyrite-siderite.water_0.90.siderite_0.50",
        pyriteSiderite,
        "H2S",
        fugacities,
        400.0,
        100.0,
        false);

    SolidGasReactionEquilibrium cinnabarPyriteSiderite = mercury.get("cinnabar-pyrite-siderite");
    Map<String, Double> methaneCo2 = new LinkedHashMap<>();
    methaneCo2.put("methane", 10.0);
    methaneCo2.put("CO2", 1.0);
    bufferState(
        "hg.conditional.cinnabar-pyrite-siderite.methane_co2",
        cinnabarPyriteSiderite,
        "mercury",
        methaneCo2,
        400.0,
        100.0,
        true);

    Map<String, Double> liquidMercuryActivities = new LinkedHashMap<>();
    liquidMercuryActivities.put("liquid mercury", 0.9);
    SolidGasReactionEquilibrium liquidMercury = mercury.get("liquid-mercury");
    applyActivities(liquidMercury, liquidMercuryActivities);
    bufferState(
        "hg.activity.liquid-mercury.activity_0.90",
        liquidMercury,
        "mercury",
        new LinkedHashMap<>(),
        400.0,
        100.0,
        true);
    print(
        "hg.activity.liquid-mercury.poynting_T400_P100",
        () ->
            Math.exp(
                    liquidMercury.getLnEquilibriumGasFugacity(
                        "mercury", new LinkedHashMap<>(), 400.0, 100.0))
                / MineralMercuryBuffers.mercuryVapourPressure(400.0));

    attempt(
        "refusal.h2s.missing_methane",
        () ->
            h2s.get("pyrite-siderite")
                .getLnEquilibriumGasFugacity(
                    "H2S", new LinkedHashMap<>(), 400.0, 100.0));
    Map<String, Double> zeroMethane = new LinkedHashMap<>();
    zeroMethane.put("methane", 0.0);
    zeroMethane.put("CO2", 1.0);
    attempt(
        "refusal.h2s.zero_methane",
        () ->
            h2s.get("pyrite-siderite")
                .getLnEquilibriumGasFugacity("H2S", zeroMethane, 400.0, 100.0));
    Map<String, Double> negativeMethane = new LinkedHashMap<>();
    negativeMethane.put("methane", -1.0);
    negativeMethane.put("CO2", 1.0);
    attempt(
        "refusal.h2s.negative_methane",
        () ->
            h2s.get("pyrite-siderite")
                .getLnEquilibriumGasFugacity("H2S", negativeMethane, 400.0, 100.0));
    attempt("refusal.activity.zero", () -> h2s.get("pyrite-siderite").setActivity("water", 0.0));
    attempt(
        "refusal.activity.negative",
        () -> h2s.get("pyrite-siderite").setActivity("water", -0.1));
    attempt(
        "refusal.activity.gas",
        () -> h2s.get("pyrite-siderite").setActivity("methane", 0.5));
    attempt(
        "refusal.activity.not_in_reaction",
        () -> h2s.get("pyrite-pyrrhotite").setActivity("calcite", 0.5));
    attempt(
        "refusal.activity.wrong_polymorph",
        () -> mercury.get("metacinnabar-methane").setActivity("cinnabar", 0.5));
  }

  public static void main(String[] args) {
    speciesSection();
    reactionSection();
    bufferSection();
  }
}

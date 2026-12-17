// Production-chemical compatibility rules and assessor, for the
// `process.chemical_compatibility_assessor` id.
//
//     javac -proc:none -cp neqsim-d9957c3.jar ChemicalCompatibilityProbe.java
//     java -cp .:neqsim-d9957c3.jar ChemicalCompatibilityProbe > captures/chemical_compatibility_probe.tsv
//
// `ChemicalInteractionRule` loads `chemical_compatibility_rules.csv` and matches
// two `ProductionChemical` operands or one chemical against an environment tag;
// `ChemicalCompatibilityAssessor` evaluates a set of chemicals into a verdict, an
// issue list, a pairwise matrix and thermal-stability flags. Every rule, its
// classification and matching, the threshold boundaries and every evaluation state
// are probed. Output is tab-separated.

import neqsim.process.chemistry.ChemicalCompatibilityAssessor;
import neqsim.process.chemistry.ChemicalInteractionRule;
import neqsim.process.chemistry.ProductionChemical;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

public class ChemicalCompatibilityProbe {
  static final String HEADER =
      "label\tkind\tindex\tstatus\tvalue"
          + "\tchemical1type\tchemical1ingredient\tchemical2type\tchemical2ingredient"
          + "\tcondition\tseverity\tmechanism\tmitigation"
          + "\tverdict\thighest_severity"
          + "\tcategory\tchemical1\tchemical2\tchemical\tother\tmatrix_label\tstable\textra";

  static final String[] TYPE_NAMES = {
    "SCALE_INHIBITOR", "CORROSION_INHIBITOR", "HYDRATE_INHIBITOR_THERMODYNAMIC",
    "HYDRATE_INHIBITOR_LDHI", "DEMULSIFIER", "WAX_INHIBITOR", "ASPHALTENE_INHIBITOR",
    "BIOCIDE", "OXYGEN_SCAVENGER", "H2S_SCAVENGER", "ANTIFOAM", "DRAG_REDUCER",
    "PH_ADJUSTER", "ACID", "CHELANT", "OTHER"
  };

  public static void main(String[] args) {
    System.out.println(HEADER);
    List<ChemicalInteractionRule> rules = ChemicalInteractionRule.loadDefaultRules();
    emitRuleTable(rules);
    emitRuleBehaviour(rules);
    emitCustomRules();
    emitThresholds();
    emitEvaluations();
    emitCustomEvaluation();
    emitStandards();
  }

  // ── Rule table ─────────────────────────────────────────────────────────────

  static void emitRuleTable(List<ChemicalInteractionRule> rules) {
    row("default_rule_count", "rules_count", -1, "ok", Integer.toString(rules.size()),
        "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "");
    for (int i = 0; i < rules.size(); i++) {
      ChemicalInteractionRule r = rules.get(i);
      row("rule_" + pad(i), "rule", i, "ok", Boolean.toString(r.isEnvironmentRule()),
          nz(r.getChemical1Type()), nz(r.getChemical1Ingredient()),
          nz(r.getChemical2Type()), nz(r.getChemical2Ingredient()),
          nz(r.getCondition()), r.getSeverity().name(), nz(r.getMechanism()), nz(r.getMitigation()),
          "", "", "", "", "", "", "", "", "", "");
    }
  }

  // ── Rule behaviour through the default table ───────────────────────────────

  static void emitRuleBehaviour(List<ChemicalInteractionRule> rules) {
    for (int i = 0; i < rules.size(); i++) {
      ChemicalInteractionRule r = rules.get(i);
      if (r.isEnvironmentRule()) {
        ProductionChemical a = construct(r.getChemical1Type(), r.getChemical1Ingredient(), "A");
        if (a == null) {
          row("rule_env_" + pad(i), "rule_env", i, "unconstructible", "",
              nz(r.getChemical1Type()), nz(r.getChemical1Ingredient()),
              nz(r.getChemical2Type()), nz(r.getChemical2Ingredient()),
              nz(r.getCondition()), r.getSeverity().name(), nz(r.getMechanism()), nz(r.getMitigation()),
              "", "", "", "", "", "", "", "", "", nz(r.getChemical2Type()));
          continue;
        }
        double[] env = environmentFor(r.getChemical2Type(), r.getChemical2Ingredient());
        boolean unary = r.matches(a, null);
        boolean matched = r.environmentMatches(env[0], env[1], env[2], env[3], env[4] == 1.0 ? "carbon_steel" : "316L");
        String extra = String.format(Locale.ROOT, "T=%s;Ca=%s;Fe=%s;HCO3=%s;material=%s",
            Double.toString(env[0]), Double.toString(env[1]), Double.toString(env[2]),
            Double.toString(env[3]), env[4] == 1.0 ? "carbon_steel" : "316L");
        row("rule_env_" + pad(i), "rule_env", i, "ok",
            "unary=" + unary + ";env=" + matched,
            nz(r.getChemical1Type()), nz(r.getChemical1Ingredient()),
            nz(r.getChemical2Type()), nz(r.getChemical2Ingredient()),
            nz(r.getCondition()), r.getSeverity().name(), nz(r.getMechanism()), nz(r.getMitigation()),
            "", "", "", "", "", "", "", "", "", extra);
      } else {
        ProductionChemical a = construct(r.getChemical1Type(), r.getChemical1Ingredient(), "A");
        ProductionChemical b = construct(r.getChemical2Type(), r.getChemical2Ingredient(), "B");
        if (a == null || b == null) {
          row("rule_pair_" + pad(i), "rule_pair", i, "unconstructible", "",
              nz(r.getChemical1Type()), nz(r.getChemical1Ingredient()),
              nz(r.getChemical2Type()), nz(r.getChemical2Ingredient()),
              nz(r.getCondition()), r.getSeverity().name(), nz(r.getMechanism()), nz(r.getMitigation()),
              "", "", "", "", "", "", "", "", "", "operand type is not a ChemicalType");
          continue;
        }
        row("rule_pair_" + pad(i), "rule_pair", i, "ok",
            "forward=" + r.matches(a, b) + ";reverse=" + r.matches(b, a),
            a.getType().name(), nz(a.getActiveIngredient()), b.getType().name(), nz(b.getActiveIngredient()),
            nz(r.getCondition()), r.getSeverity().name(), nz(r.getMechanism()), nz(r.getMitigation()),
            "", "", "", "", "", "", "", "", "", "");
      }
    }
  }

  // ── Custom rules: aliases, wildcards, null operands, classification ────────

  static void emitCustomRules() {
    ProductionChemical ciImid = chem("CI", "CORROSION_INHIBITOR", "imidazoline", -20, 150);
    ProductionChemical siPhos = chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175);
    ProductionChemical siPoly = chem("SIP", "SCALE_INHIBITOR", "polymaleate", 0, 175);
    ProductionChemical hhiMeg = chem("HMEG", "HYDRATE_INHIBITOR_THERMODYNAMIC", "MEG", -50, 200);
    ProductionChemical any = chem("ANY", "OTHER", "anything", -20, 150);
    ProductionChemical nullIngredient = chem("NULLAI", "CORROSION_INHIBITOR", "imidazoline", -20, 150);
    nullIngredient.setActiveIngredient(null);
    ProductionChemical emptyIngredient = chem("EMPTYAI", "CORROSION_INHIBITOR", "", -20, 150);

    customMatch("custom_lowercase_spec",
        rule("corrosion_inhibitor", "IMIDAZOLINE", "scale_inhibitor", "PHOSPHONATE", "x", "HIGH"),
        ciImid, siPhos);
    customMatch("custom_uppercase_spec",
        rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "x", "HIGH"),
        ciImid, siPhos);
    customMatch("custom_alias_thermodynamic_hhi",
        rule("THERMODYNAMIC_HHI", "MEG", "SCALE_INHIBITOR", "phosphonate", "x", "LOW"),
        hhiMeg, siPhos);
    customMatch("custom_alias_enum_name",
        rule("HYDRATE_INHIBITOR_THERMODYNAMIC", "MEG", "SCALE_INHIBITOR", "phosphonate", "x", "LOW"),
        hhiMeg, siPhos);
    customMatch("custom_wildcard_type_and_ingredient",
        rule("*", "*", "*", "*", "x", "INFO"), any, siPoly);
    customMatch("custom_null_ingredient_spec",
        rule("CORROSION_INHIBITOR", null, "SCALE_INHIBITOR", "phosphonate", "x", "LOW"),
        ciImid, siPhos);
    customMatch("custom_empty_ingredient_spec",
        rule("CORROSION_INHIBITOR", "", "SCALE_INHIBITOR", "", "x", "LOW"),
        ciImid, siPhos);
    customMatch("custom_null_active_ingredient",
        rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "x", "LOW"),
        nullIngredient, siPhos);
    customMatch("custom_empty_active_ingredient",
        rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "x", "LOW"),
        emptyIngredient, siPhos);
    customMatch("custom_wildcard_ingredient_with_null_active",
        rule("CORROSION_INHIBITOR", "*", "SCALE_INHIBITOR", "phosphonate", "x", "LOW"),
        nullIngredient, siPhos);

    ChemicalInteractionRule unary = rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate",
        "x", "HIGH");
    valueRow("custom_unary_operand1_matches", "match", unary.matches(ciImid, null));
    valueRow("custom_unary_operand2_only_no_match", "match", unary.matches(siPhos, null));

    valueRow("classify_water_high_temperature", "classify",
        rule("*", "*", "water_high_temperature", "T>80C", "x", "LOW").isEnvironmentRule());
    valueRow("classify_water_low_water_cut", "classify",
        rule("*", "*", "water_low_water_cut", "wc<5pct", "x", "LOW").isEnvironmentRule());
    valueRow("classify_produced_water_high_calcium", "classify",
        rule("*", "*", "produced_water_high_calcium", "Ca>1mgL", "x", "LOW").isEnvironmentRule());
    valueRow("classify_operating_low_temperature", "classify",
        rule("*", "*", "operating_low_temperature", "T<10C", "x", "LOW").isEnvironmentRule());
    valueRow("classify_gas_lift_high_co2", "classify",
        rule("*", "*", "gas_lift_high_co2", "CO2>5mol", "x", "LOW").isEnvironmentRule());
    valueRow("classify_material_carbon_steel", "classify",
        rule("*", "*", "material_carbon_steel", "*", "x", "LOW").isEnvironmentRule());
    valueRow("classify_material_316L", "classify",
        rule("*", "*", "material_316L", "T>60C", "x", "LOW").isEnvironmentRule());
    valueRow("classify_uppercase_water_prefix", "classify",
        rule("*", "*", "Water_high_calcium", "Ca>1mgL", "x", "LOW").isEnvironmentRule());
  }

  static void customMatch(String label, ChemicalInteractionRule r, ProductionChemical a, ProductionChemical b) {
    row(label, "custom_match", -1, "ok",
        "forward=" + r.matches(a, b) + ";reverse=" + r.matches(b, a),
        a.getType().name(), nz(a.getActiveIngredient()), b.getType().name(), nz(b.getActiveIngredient()),
        nz(r.getCondition()), r.getSeverity().name(), nz(r.getMechanism()), nz(r.getMitigation()),
        "", "", "", "", "", "", "", "", "", "");
  }

  static void valueRow(String label, String kind, boolean value) {
    row(label, kind, -1, "ok", Boolean.toString(value),
        "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "");
  }

  // ── Threshold and environment matching boundaries ──────────────────────────

  static void emitThresholds() {
    ChemicalInteractionRule ca = rule("*", "*", "water_high_calcium", "Ca>2000mgL", "x", "MEDIUM");
    env("ca_1999_999", ca, 60, 1999.999, 0, 0, "carbon_steel");
    env("ca_2000_equal", ca, 60, 2000.0, 0, 0, "carbon_steel");
    env("ca_2000_001", ca, 60, 2000.001, 0, 0, "carbon_steel");

    ChemicalInteractionRule temp = rule("*", "*", "water_high_temperature", "T>80C", "x", "HIGH");
    env("temp_79_999", temp, 79.999, 0, 0, 0, "carbon_steel");
    env("temp_80_equal", temp, 80.0, 0, 0, 0, "carbon_steel");
    env("temp_80_001", temp, 80.001, 0, 0, 0, "carbon_steel");

    ChemicalInteractionRule fe = rule("*", "*", "water_high_iron", "Fe>10mgL", "x", "MEDIUM");
    env("fe_10_equal", fe, 60, 0, 10.0, 0, "carbon_steel");
    env("fe_10_001", fe, 60, 0, 10.001, 0, "carbon_steel");

    ChemicalInteractionRule hco3 = rule("*", "*", "water_high_carbonate", "HCO3>200mgL", "x", "INFO");
    env("hco3_200_equal", hco3, 60, 0, 0, 200.0, "carbon_steel");
    env("hco3_200_001", hco3, 60, 0, 0, 200.001, "carbon_steel");

    ChemicalInteractionRule csT = rule("*", "*", "material_carbon_steel", "T>60C", "x", "MEDIUM");
    env("material_cs_t60_equal", csT, 60.0, 0, 0, 0, "carbon_steel");
    env("material_cs_t60_001", csT, 60.001, 0, 0, 0, "carbon_steel");
    env("material_carbon_word", csT, 70, 0, 0, 0, "CARBON steel");
    env("material_carbon_only", csT, 70, 0, 0, 0, "Carbon");
    env("material_cs_316L", csT, 70, 0, 0, 0, "316L");
    env("material_cs_empty", csT, 70, 0, 0, 0, "");
    env("material_cs_null", csT, 70, 0, 0, 0, null);

    ChemicalInteractionRule csLt = rule("*", "*", "material_carbon_steel", "T<60C", "x", "LOW");
    env("material_cs_lt_59_999", csLt, 59.999, 0, 0, 0, "carbon_steel");
    env("material_cs_lt_60_equal", csLt, 60.0, 0, 0, 0, "carbon_steel");
    env("material_cs_lt_60_001", csLt, 60.001, 0, 0, 0, "carbon_steel");

    ChemicalInteractionRule csStar = rule("*", "*", "material_carbon_steel", "*", "x", "HIGH");
    env("material_cs_star_20", csStar, 20, 0, 0, 0, "carbon_steel");
    env("material_cs_star_200", csStar, 200, 0, 0, 0, "carbon_steel");
    env("material_cs_star_316L", csStar, 200, 0, 0, 0, "316L");
    ChemicalInteractionRule csEmpty = rule("*", "*", "material_carbon_steel", "", "x", "HIGH");
    env("material_cs_empty_spec", csEmpty, 200, 0, 0, 0, "carbon_steel");

    ChemicalInteractionRule velocity = rule("*", "*", "material_carbon_steel", "velocity>5mps", "x", "HIGH");
    env("material_velocity_unsupported", velocity, 150, 0, 0, 0, "carbon_steel");
    ChemicalInteractionRule o2 = rule("*", "*", "material_carbon_steel", "O2<10ppb", "x", "INFO");
    env("material_o2_unsupported", o2, 150, 0, 0, 0, "carbon_steel");
    ChemicalInteractionRule wc = rule("*", "*", "material_carbon_steel", "wc<5pct", "x", "LOW");
    env("material_wc_unsupported", wc, 150, 0, 0, 0, "carbon_steel");
    ChemicalInteractionRule m316 = rule("*", "*", "material_316L", "T>60C", "x", "HIGH");
    env("material_316L_never", m316, 100, 0, 0, 0, "316L");

    ChemicalInteractionRule h2s = rule("*", "*", "water_high_h2s", "pH2S>0.01bar", "x", "LOW");
    env("water_h2s_unsupported", h2s, 100, 10000, 1000, 1000, "carbon_steel");
    ChemicalInteractionRule cl = rule("*", "*", "water_high_chloride", "Cl>50000mgL", "x", "LOW");
    env("water_chloride_unsupported", cl, 100, 10000, 1000, 1000, "carbon_steel");
    ChemicalInteractionRule ba = rule("*", "*", "water_high_barium", "Ba>50mgL", "x", "HIGH");
    env("water_barium_unsupported", ba, 100, 10000, 1000, 1000, "carbon_steel");
    ChemicalInteractionRule lowWc = rule("*", "*", "water_low_water_cut", "wc<5pct", "x", "LOW");
    env("water_low_water_cut_unsupported", lowWc, 100, 10000, 1000, 1000, "carbon_steel");
    ChemicalInteractionRule upper = rule("*", "*", "Water_high_calcium", "Ca>1mgL", "x", "LOW");
    env("water_uppercase_tag_not_env", upper, 100, 10000, 1000, 1000, "carbon_steel");

    ChemicalInteractionRule bare = rule("*", "*", "water_high_calcium", "Ca2000", "x", "MEDIUM");
    env("threshold_default_operator_equal", bare, 60, 2000.0, 0, 0, "carbon_steel");
    env("threshold_default_operator_above", bare, 60, 2000.001, 0, 0, "carbon_steel");
    ChemicalInteractionRule noDigits = rule("*", "*", "water_high_calcium", "Ca", "x", "MEDIUM");
    env("threshold_empty_body_refused", noDigits, 60, 99999, 0, 0, "carbon_steel");
    ChemicalInteractionRule letters = rule("*", "*", "water_high_calcium", "Ca>abc", "x", "MEDIUM");
    env("threshold_letters", letters, 60, 99999, 0, 0, "carbon_steel");
    ChemicalInteractionRule negative = rule("*", "*", "water_high_calcium", "Ca<-5", "x", "MEDIUM");
    env("threshold_less_negative_minus_6", negative, 60, -6.0, 0, 0, "carbon_steel");
    env("threshold_less_negative_minus_5", negative, 60, -5.0, 0, 0, "carbon_steel");
    ChemicalInteractionRule decimal = rule("*", "*", "water_high_calcium", "Ca>2000.5mgL", "x", "MEDIUM");
    env("threshold_decimal_equal", decimal, 60, 2000.5, 0, 0, "carbon_steel");
    env("threshold_decimal_above", decimal, 60, 2000.5001, 0, 0, "carbon_steel");
    ChemicalInteractionRule less = rule("*", "*", "water_high_calcium", "Ca<2000", "x", "LOW");
    env("threshold_less_below", less, 60, 1999.9, 0, 0, "carbon_steel");
    env("threshold_less_equal", less, 60, 2000.0, 0, 0, "carbon_steel");
  }

  static void env(String label, ChemicalInteractionRule r, double t, double ca, double fe, double hco3,
      String material) {
    String extra = String.format(Locale.ROOT, "T=%s;Ca=%s;Fe=%s;HCO3=%s;material=%s",
        Double.toString(t), Double.toString(ca), Double.toString(fe), Double.toString(hco3),
        material == null ? "<null>" : material);
    try {
      boolean matched = r.environmentMatches(t, ca, fe, hco3, material);
      row(label, "envmatch", -1, "ok", Boolean.toString(matched),
          "", "", nz(r.getChemical2Type()), nz(r.getChemical2Ingredient()),
          "", "", "", "", "", "", "", "", "", "", "", "", "", extra);
    } catch (RuntimeException ex) {
      row(label, "envmatch", -1, "refused", ex.getClass().getName(),
          "", "", nz(r.getChemical2Type()), nz(r.getChemical2Ingredient()),
          "", "", "", "", "", "", "", "", "", "", "", "", "", extra);
    }
  }

  // ── Evaluation states ──────────────────────────────────────────────────────

  static void emitEvaluations() {
    productionEvaluation("eval_empty", new ArrayList<ProductionChemical>(), 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> single = new ArrayList<ProductionChemical>();
    single.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    productionEvaluation("eval_single_stable", single, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> unstable = new ArrayList<ProductionChemical>();
    unstable.add(chem("CI", "CORROSION_INHIBITOR", "imidazoline", -20.5, 59.5));
    productionEvaluation("eval_thermal_exceeded", unstable, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> inclusiveMin = new ArrayList<ProductionChemical>();
    inclusiveMin.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 60, 100));
    productionEvaluation("eval_thermal_inclusive_min", inclusiveMin, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> inclusiveMax = new ArrayList<ProductionChemical>();
    inclusiveMax.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 60));
    productionEvaluation("eval_thermal_inclusive_max", inclusiveMax, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> highPair = new ArrayList<ProductionChemical>();
    highPair.add(chem("CI", "CORROSION_INHIBITOR", "imidazoline", 0, 150));
    highPair.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    productionEvaluation("eval_pair_high", highPair, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> reversePair = new ArrayList<ProductionChemical>();
    reversePair.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    reversePair.add(chem("CI", "CORROSION_INHIBITOR", "imidazoline", 0, 150));
    productionEvaluation("eval_pair_reverse_input", reversePair, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> multi = new ArrayList<ProductionChemical>();
    multi.add(chem("CAUSTIC", "PH_ADJUSTER", "caustic", 0, 200));
    multi.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    productionEvaluation("eval_multi_rules_same_pair", multi, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> medium = new ArrayList<ProductionChemical>();
    medium.add(chem("CI", "CORROSION_INHIBITOR", "imidazoline", 0, 150));
    medium.add(chem("DEM", "DEMULSIFIER", "nonionic", -20, 150));
    productionEvaluation("eval_medium", medium, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> low = new ArrayList<ProductionChemical>();
    low.add(chem("H2S", "H2S_SCAVENGER", "MEA-triazine", 0, 200));
    low.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    productionEvaluation("eval_low", low, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> info = new ArrayList<ProductionChemical>();
    info.add(chem("HCL", "ACID", "HCl", 0, 200));
    productionEvaluation("eval_info", info, 60, 0, 0, 201, "carbon_steel", null);

    List<ProductionChemical> envMaterial = new ArrayList<ProductionChemical>();
    envMaterial.add(chem("HCL", "ACID", "HCl", 0, 200));
    productionEvaluation("eval_material_carbon_steel", envMaterial, 70, 0, 0, 0, "Carbon Steel", null);
    productionEvaluation("eval_material_316L", envMaterial, 70, 0, 0, 0, "316L", null);

    List<ProductionChemical> order = new ArrayList<ProductionChemical>();
    order.add(chem("A", "CORROSION_INHIBITOR", "imidazoline", 0, 50));
    order.add(chem("B", "SCALE_INHIBITOR", "phosphonate", 0, 200));
    order.add(chem("C", "DEMULSIFIER", "nonionic", 0, 40));
    productionEvaluation("eval_order", order, 60, 2500, 0, 0, "carbon_steel", null);

    List<ProductionChemical> duplicate = new ArrayList<ProductionChemical>();
    duplicate.add(chem("DUP", "CORROSION_INHIBITOR", "imidazoline", 0, 50));
    duplicate.add(chem("DUP", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    productionEvaluation("eval_duplicate_names", duplicate, 60, 0, 0, 0, "carbon_steel", null);

    List<ProductionChemical> unsupportedChem = new ArrayList<ProductionChemical>();
    unsupportedChem.add(chem("EVA", "WAX_INHIBITOR", "EVA", -20, 200));
    productionEvaluation("eval_unmatched_operand_type", unsupportedChem, 5, 0, 0, 0, "carbon_steel", null);
  }

  static void emitCustomEvaluation() {
    List<ProductionChemical> chemicals = new ArrayList<ProductionChemical>();
    chemicals.add(chem("CI", "CORROSION_INHIBITOR", "imidazoline", 0, 150));
    chemicals.add(chem("SI", "SCALE_INHIBITOR", "phosphonate", 0, 175));
    List<ChemicalInteractionRule> rules = new ArrayList<ChemicalInteractionRule>();
    rules.add(rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "custom_low", "LOW"));
    rules.add(rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "custom_high", "HIGH"));
    rules.add(rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "custom_medium", "MEDIUM"));
    rules.add(rule("CORROSION_INHIBITOR", "imidazoline", "SCALE_INHIBITOR", "phosphonate", "custom_low_two", "LOW"));
    ChemicalCompatibilityAssessor a = assessor(chemicals, 60, 0, 0, 0, "carbon_steel", rules);
    a.evaluate();
    emitState("eval_custom_rule_order", a);
  }

  static void productionEvaluation(String label, List<ProductionChemical> chemicals, double t, double ca,
      double fe, double hco3, String material, List<ChemicalInteractionRule> rules) {
    ChemicalCompatibilityAssessor a = assessor(chemicals, t, ca, fe, hco3, material, rules);
    a.evaluate();
    emitState(label, a);
  }

  static ChemicalCompatibilityAssessor assessor(List<ProductionChemical> chemicals, double t, double ca,
      double fe, double hco3, String material, List<ChemicalInteractionRule> rules) {
    ChemicalCompatibilityAssessor a = new ChemicalCompatibilityAssessor();
    if (rules != null) {
      a.setRules(rules);
    }
    a.setTemperatureCelsius(t);
    a.setCalciumMgL(ca);
    a.setIronMgL(fe);
    a.setBicarbonateMgL(hco3);
    a.setMaterial(material);
    for (ProductionChemical c : chemicals) {
      a.addChemical(c);
    }
    return a;
  }

  static void emitState(String label, ChemicalCompatibilityAssessor a) {
    List<Map<String, Object>> issues = a.getIssues();
    Map<String, Map<String, String>> matrix = a.getInteractionMatrix();
    Map<String, Boolean> stability = a.getThermalStability();
    int matrixCells = 0;
    for (Map<String, String> row : matrix.values()) {
      matrixCells += row.size();
    }
    row(label, "state", -1, "ok",
        "issues=" + issues.size() + ";matrix=" + matrixCells + ";stability=" + stability.size()
            + ";evaluated=" + a.isEvaluated(),
        "", "", "", "", "", "", "", "",
        a.getVerdict().name(), a.getHighestSeverity().name(),
        "", "", "", "", "", "", "", "");
    for (int i = 0; i < issues.size(); i++) {
      Map<String, Object> issue = issues.get(i);
      row(label, "issue", i, "ok", "",
          "", "", "", "", "", text(issue.get("severity")), text(issue.get("mechanism")),
          text(issue.get("mitigation")),
          "", "", text(issue.get("category")), text(issue.get("chemical1")), text(issue.get("chemical2")),
          "", "", "", "", "");
    }
    int mi = 0;
    for (Map.Entry<String, Map<String, String>> outer : matrix.entrySet()) {
      for (Map.Entry<String, String> inner : outer.getValue().entrySet()) {
        row(label, "matrix", mi++, "ok", "",
            "", "", "", "", "", "", "", "",
            "", "", "", "", "", outer.getKey(), inner.getKey(), inner.getValue(), "", "");
      }
    }
    int si = 0;
    for (Map.Entry<String, Boolean> entry : stability.entrySet()) {
      row(label, "stability", si++, "ok", "",
          "", "", "", "", "", "", "", "",
          "", "", "", "", "", entry.getKey(), "", "", Boolean.toString(entry.getValue()), "");
    }
  }

  static void emitStandards() {
    ChemicalCompatibilityAssessor a = new ChemicalCompatibilityAssessor();
    List<Map<String, Object>> standards = a.getStandardsApplied();
    row("standards_count", "standards_count", -1, "ok", Integer.toString(standards.size()),
        "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "");
    for (int i = 0; i < standards.size(); i++) {
      Map<String, Object> s = standards.get(i);
      row("standard_" + i, "standard", i, "ok", "",
          "", "", "", "", "", "", "", "", "", "", text(s.get("topic")), "", "",
          text(s.get("code")), text(s.get("organisation")), "", "", "");
    }
  }

  // ── Construction helpers ───────────────────────────────────────────────────

  static ProductionChemical chem(String name, String type, String ingredient, double minC, double maxC) {
    ProductionChemical c = new ProductionChemical(name, ProductionChemical.ChemicalType.valueOf(type));
    c.setActiveIngredient(ingredient);
    c.setTemperatureRangeC(minC, maxC);
    return c;
  }

  static ProductionChemical construct(String typeSpec, String ingredientSpec, String name) {
    if (typeSpec == null) {
      return null;
    }
    String spec = typeSpec;
    if ("*".equals(spec)) {
      spec = "OTHER";
    } else if ("THERMODYNAMIC_HHI".equals(spec)) {
      spec = "HYDRATE_INHIBITOR_THERMODYNAMIC";
    }
    boolean valid = false;
    for (String n : TYPE_NAMES) {
      if (n.equals(spec)) {
        valid = true;
        break;
      }
    }
    if (!valid) {
      return null;
    }
    String ingredient = ingredientSpec == null ? "" : ingredientSpec;
    if ("*".equals(ingredient)) {
      ingredient = "anyIngredient";
    }
    return chem(name, spec, ingredient, -100, 300);
  }

  static ChemicalInteractionRule rule(String c1t, String c1i, String c2t, String c2i, String condition,
      String severity) {
    return new ChemicalInteractionRule(c1t, c1i, c2t, c2i, condition,
        ChemicalInteractionRule.Severity.valueOf(severity), "custom mechanism", "custom mitigation");
  }

  static double[] environmentFor(String tag, String ingredient) {
    double t = 100;
    double ca = 10000;
    double fe = 1000;
    double hco3 = 10000;
    double material = 1.0;
    if ("water_high_temperature".equals(tag)) {
      t = satisfy(ingredient, "T", 100);
    } else if ("water_high_calcium".equals(tag)) {
      ca = satisfy(ingredient, "Ca", 10000);
    } else if ("water_high_iron".equals(tag)) {
      fe = satisfy(ingredient, "Fe", 1000);
    } else if ("water_high_carbonate".equals(tag)) {
      hco3 = satisfy(ingredient, "HCO3", 10000);
    } else if ("material_carbon_steel".equals(tag)) {
      String spec = ingredient == null ? "" : ingredient.trim();
      if (spec.startsWith("T")) {
        t = satisfy(spec, "T", 100);
      }
    } else {
      material = 0.0;
    }
    return new double[] {t, ca, fe, hco3, material};
  }

  static double satisfy(String spec, String key, double fallback) {
    if (spec == null || !spec.startsWith(key)) {
      return fallback;
    }
    String body = spec.substring(key.length());
    char op = body.isEmpty() ? '>' : body.charAt(0);
    if (op == '>' || op == '<') {
      body = body.substring(1);
    }
    StringBuilder digits = new StringBuilder();
    for (int i = 0; i < body.length(); i++) {
      char c = body.charAt(i);
      if (Character.isDigit(c) || c == '.' || c == '-') {
        digits.append(c);
      } else {
        break;
      }
    }
    double threshold;
    try {
      threshold = Double.parseDouble(digits.toString());
    } catch (NumberFormatException ex) {
      return fallback;
    }
    return op == '<' ? threshold - 1.0 : threshold + 1.0;
  }

  static String text(Object value) {
    return value == null ? "" : value.toString();
  }

  static String nz(String value) {
    return value == null ? "<null>" : value;
  }

  static String pad(int index) {
    return String.format(Locale.ROOT, "%02d", index);
  }

  static void row(String label, String kind, int index, String status, String value,
      String c1t, String c1i, String c2t, String c2i, String condition, String severity,
      String mechanism, String mitigation, String verdict, String highest,
      String category, String chemical1, String chemical2, String chemical, String other,
      String matrixLabel, String stable, String extra) {
    System.out.println(String.join("\t",
        nz(label), nz(kind), Integer.toString(index), nz(status), nz(value),
        nz(c1t), nz(c1i), nz(c2t), nz(c2i), nz(condition), nz(severity), nz(mechanism), nz(mitigation),
        nz(verdict), nz(highest), nz(category), nz(chemical1), nz(chemical2),
        nz(chemical), nz(other), nz(matrixLabel), nz(stable), nz(extra)));
  }
}

// The refinery blend screening classes, as NeqSim computes them.
//
// Six immutable classes in `neqsim.thermo.characterization`: the ideal-additive-volume assay
// blend, the Refutas viscosity blend, the quality-constrained binary envelope, the batch
// receipt, and the label-addressable source ledger. None constructs a Phase, a System or a
// flash. The linear optimiser is a separate probe because it needs an optimal-vertex count.
//
//   javac -proc:none -cp /path/to/neqsim-588eeac.jar RefineryBlendProbe.java
//   java -cp .:/path/to/neqsim-588eeac.jar RefineryBlendProbe > captures/refinery_blend_probe.tsv

import java.util.Arrays;
import neqsim.thermo.characterization.RefineryAssayBlend;
import neqsim.thermo.characterization.RefineryBinaryBlendEnvelope;
import neqsim.thermo.characterization.RefineryBlendBatch;
import neqsim.thermo.characterization.RefineryBlendSourceLedger;
import neqsim.thermo.characterization.RefineryViscosityBlend;

public class RefineryBlendProbe {

  private interface Body {
    void run();
  }

  private static void section(String label, Body body) {
    System.out.printf("=== %s%n", label);
    try {
      body.run();
    } catch (RuntimeException e) {
      System.out.printf("refused = %s%n",
          e.getMessage() == null ? e.toString() : e.getMessage().split("\n")[0]);
    }
    System.out.println();
  }

  private static void value(String key, double v) {
    System.out.printf("%s = %.17g%n", key, v);
  }

  private static void vector(String key, double[] values) {
    StringBuilder line = new StringBuilder();
    for (int i = 0; i < values.length; i++) {
      if (i > 0) {
        line.append(", ");
      }
      line.append(String.format("%.17g", values[i]));
    }
    System.out.printf("%s = [%s]%n", key, line);
  }

  private static void assayBlend(String label, RefineryAssayBlend blend) {
    section(label, () -> {
      vector("mass_fraction", blend.getMassFractions());
      value("specific_gravity", blend.getSpecificGravity());
      value("api_gravity", blend.getApiGravity());
      value("density_kg_per_m3_at_60f", blend.getDensityKgPerCubicMetreAt60F());
      System.out.printf("has_assay_qualities = %s%n", blend.hasAssayQualities());
      if (blend.hasAssayQualities()) {
        value("sulfur_mass_fraction", blend.getSulfurMassFraction());
        value("nitrogen_mass_fraction", blend.getNitrogenMassFraction());
        value("sulfur_mass_percent", blend.getSulfurMassPercent());
        value("nitrogen_mass_percent", blend.getNitrogenMassPercent());
      } else {
        System.out.println("qualities_refused = absent");
      }
    });
  }

  public static void main(String[] args) {
    // Three sources, one of them zero-mass: its gravity and qualities are never read, and the
    // mass fraction is still reported.
    assayBlend("assay_blend_sg_only",
        RefineryAssayBlend.fromBulkProperties(new double[] {1000.0, 500.0, 0.0},
            new double[] {0.85, 0.92, 0.75}));

    assayBlend("assay_blend_with_qualities",
        RefineryAssayBlend.fromBulkProperties(new double[] {1000.0, 500.0, 0.0},
            new double[] {0.85, 0.92, 0.75}, new double[] {0.005, 0.03, 0.0},
            new double[] {0.0005, 0.002, 0.0}));

    section("assay_blend_length_mismatch", () -> assayBlend("inner", RefineryAssayBlend
        .fromBulkProperties(new double[] {1.0, 2.0}, new double[] {0.8, 0.9, 0.95})));

    section("assay_blend_negative_mass", () -> assayBlend("inner",
        RefineryAssayBlend.fromBulkProperties(new double[] {1.0, -2.0},
            new double[] {0.8, 0.9})));

    section("assay_blend_zero_total_mass", () -> assayBlend("inner",
        RefineryAssayBlend.fromBulkProperties(new double[] {0.0, 0.0},
            new double[] {0.8, 0.9})));

    section("assay_blend_zero_gravity_on_positive_mass", () -> assayBlend("inner",
        RefineryAssayBlend.fromBulkProperties(new double[] {1.0, 1.0},
            new double[] {0.8, 0.0})));

    section("assay_blend_sulfur_without_nitrogen", () -> assayBlend("inner",
        RefineryAssayBlend.fromBulkProperties(new double[] {1.0, 1.0},
            new double[] {0.8, 0.9}, new double[] {0.01, 0.02}, null)));

    section("assay_blend_sulfur_out_of_range", () -> assayBlend("inner",
        RefineryAssayBlend.fromBulkProperties(new double[] {1.0, 1.0},
            new double[] {0.8, 0.9}, new double[] {0.01, 1.5}, new double[] {0.001, 0.002})));

    // Refutas: the transform, the inverse, a blend with a zero-mass source, and the clamp that
    // preserves equal-viscosity blends.
    section("viscosity_blending_number", () -> {
      value("vbn_of_2_cst", RefineryViscosityBlend.calculateViscosityBlendingNumber(2.0));
      value("vbn_of_2_5_cst", RefineryViscosityBlend.calculateViscosityBlendingNumber(2.5));
      value("vbn_of_5_cst", RefineryViscosityBlend.calculateViscosityBlendingNumber(5.0));
      value("vbn_of_30_cst", RefineryViscosityBlend.calculateViscosityBlendingNumber(30.0));
      value("inverse_of_vbn_2_5", RefineryViscosityBlend.calculateKinematicViscosityCSt(
          RefineryViscosityBlend.calculateViscosityBlendingNumber(2.5)));
    });

    section("viscosity_below_minimum", () -> value("vbn_of_0_2_cst",
        RefineryViscosityBlend.calculateViscosityBlendingNumber(0.2)));

    section("viscosity_blend_mass_basis", () -> {
      RefineryViscosityBlend blend = RefineryViscosityBlend.fromMassBasis(
          new double[] {100.0, 300.0, 0.0}, new double[] {2.5, 30.0, 5.0}, 40.0);
      vector("mass_fraction", blend.getMassFractions());
      vector("source_viscosity_blending_number", blend.getSourceViscosityBlendingNumbers());
      value("temperature_celsius", blend.getTemperatureCelsius());
      value("viscosity_blending_number", blend.getViscosityBlendingNumber());
      value("kinematic_viscosity_cst", blend.getKinematicViscosityCSt());
    });

    section("viscosity_blend_equal_sources", () -> {
      RefineryViscosityBlend blend = RefineryViscosityBlend.fromMassBasis(
          new double[] {1.0, 3.0}, new double[] {5.0, 5.0}, 40.0);
      value("viscosity_blending_number", blend.getViscosityBlendingNumber());
      value("kinematic_viscosity_cst", blend.getKinematicViscosityCSt());
    });

    section("viscosity_binary_target", () -> {
      RefineryViscosityBlend blend =
          RefineryViscosityBlend.fromBinaryTargetKinematicViscosity(2.0, 20.0, 5.0, 40.0);
      vector("mass_fraction", blend.getMassFractions());
      value("viscosity_blending_number", blend.getViscosityBlendingNumber());
      value("kinematic_viscosity_cst", blend.getKinematicViscosityCSt());
    });

    section("viscosity_binary_target_at_first_source", () -> {
      RefineryViscosityBlend blend =
          RefineryViscosityBlend.fromBinaryTargetKinematicViscosity(2.0, 20.0, 2.0, 40.0);
      vector("mass_fraction", blend.getMassFractions());
    });

    section("viscosity_binary_target_outside", () -> value("first_fraction",
        RefineryViscosityBlend.fromBinaryTargetKinematicViscosity(2.0, 20.0, 30.0, 40.0)
            .getMassFractions()[0]));

    section("viscosity_binary_equal_sources", () -> value("first_fraction",
        RefineryViscosityBlend.fromBinaryTargetKinematicViscosity(5.0, 5.0, 5.0, 40.0)
            .getMassFractions()[0]));

    // The envelope: a feasible interval, a binding constraint, an empty one, an evaluated
    // point and both cost orders.
    double[] sgs = {0.85, 0.92};
    double[] sulfurs = {0.005, 0.03};
    double[] nitrogens = {0.0005, 0.002};
    double[] viscosities = {3.0, 20.0};

    RefineryBinaryBlendEnvelope envelope = RefineryBinaryBlendEnvelope.fromQualityConstraints(sgs,
        sulfurs, nitrogens, viscosities, 40.0, 25.0, 40.0, 0.02, 0.0015, 2.5, 12.0);

    section("envelope_interval", () -> {
      value("minimum_first_mass_fraction", envelope.getMinimumFirstSourceMassFraction());
      value("maximum_first_mass_fraction", envelope.getMaximumFirstSourceMassFraction());
    });

    double midpoint = 0.5 * (envelope.getMinimumFirstSourceMassFraction()
        + envelope.getMaximumFirstSourceMassFraction());

    section("envelope_point", () -> {
      RefineryBinaryBlendEnvelope.Plan plan = envelope.evaluateAtFirstSourceMassFraction(midpoint);
      value("first_mass_fraction", plan.getFirstSourceMassFraction());
      value("second_mass_fraction", plan.getSecondSourceMassFraction());
      value("specific_gravity", plan.getAssayBlend().getSpecificGravity());
      value("api_gravity", plan.getAssayBlend().getApiGravity());
      value("sulfur_mass_fraction", plan.getAssayBlend().getSulfurMassFraction());
      value("nitrogen_mass_fraction", plan.getAssayBlend().getNitrogenMassFraction());
      value("kinematic_viscosity_cst", plan.getViscosityBlend().getKinematicViscosityCSt());
      System.out.printf("has_unit_cost = %s%n", plan.hasUnitCost());
    });

    section("envelope_min_cost_first_cheaper", () -> {
      RefineryBinaryBlendEnvelope.Plan plan = envelope.planMinimumCost(1.0, 2.0);
      value("first_mass_fraction", plan.getFirstSourceMassFraction());
      value("unit_cost_per_mass", plan.getUnitCostPerMass());
      value("api_gravity", plan.getAssayBlend().getApiGravity());
    });

    section("envelope_min_cost_second_cheaper", () -> {
      RefineryBinaryBlendEnvelope.Plan plan = envelope.planMinimumCost(2.0, 1.0);
      value("first_mass_fraction", plan.getFirstSourceMassFraction());
      value("unit_cost_per_mass", plan.getUnitCostPerMass());
      value("api_gravity", plan.getAssayBlend().getApiGravity());
    });

    section("envelope_equal_costs", () -> {
      RefineryBinaryBlendEnvelope.Plan plan = envelope.planMinimumCost(2.0, 2.0);
      value("first_mass_fraction", plan.getFirstSourceMassFraction());
    });

    section("envelope_empty_interval", () -> {
      RefineryBinaryBlendEnvelope empty = RefineryBinaryBlendEnvelope.fromQualityConstraints(sgs,
          sulfurs, nitrogens, viscosities, 40.0, 25.0, 40.0, 0.001, 0.0015, 2.5, 12.0);
      value("minimum_first_mass_fraction", empty.getMinimumFirstSourceMassFraction());
    });

    section("envelope_wrong_source_count", () -> {
      RefineryBinaryBlendEnvelope.fromQualityConstraints(new double[] {0.85, 0.9, 0.95},
          sulfurs, nitrogens, viscosities, 40.0, 25.0, 40.0, 0.02, 0.0015, 2.5, 12.0);
    });

    // The batch: source masses and additive volumes at 60 degF, a zero-mass source, and the
    // two refusals a caller controls.
    RefineryBlendBatch batch = RefineryBlendBatch.fromMassFractions(1000.0,
        new double[] {0.6, 0.3, 0.1}, new double[] {0.85, 0.9, 0.95});

    section("batch_from_mass_fractions", () -> {
      value("total_mass_kg", batch.getTotalMassKg());
      vector("source_mass_fraction", batch.getSourceMassFractions());
      vector("source_mass_kg", batch.getSourceMassesKg());
      vector("source_specific_gravity", batch.getSourceSpecificGravities());
      vector("source_volume_m3_at_60f", batch.getSourceVolumesM3At60F());
      value("total_additive_volume_m3_at_60f", batch.getTotalAdditiveVolumeM3At60F());
      value("specific_gravity", batch.getSpecificGravity());
      System.out.printf("has_cost = %s%n", batch.hasCost());
    });

    section("batch_zero_mass_source", () -> {
      RefineryBlendBatch zeroMass = RefineryBlendBatch.fromMassFractions(1000.0,
          new double[] {0.7, 0.3, 0.0}, new double[] {0.85, 0.9, 0.95});
      vector("source_mass_kg", zeroMass.getSourceMassesKg());
      vector("source_volume_m3_at_60f", zeroMass.getSourceVolumesM3At60F());
      value("specific_gravity", zeroMass.getSpecificGravity());
    });

    section("batch_bad_closure", () -> RefineryBlendBatch.fromMassFractions(1000.0,
        new double[] {0.5, 0.4}, new double[] {0.85, 0.9}));

    section("batch_zero_total_mass", () -> RefineryBlendBatch.fromMassFractions(0.0,
        new double[] {0.5, 0.5}, new double[] {0.85, 0.9}));

    section("batch_zero_gravity_on_positive_mass", () ->
        RefineryBlendBatch.fromMassFractions(1000.0, new double[] {0.5, 0.5},
            new double[] {0.85, 0.0}));

    // The ledger: receipts in order, lookup by exact identifier, and the identifier refusals.
    section("ledger_receipts", () -> {
      RefineryBlendSourceLedger ledger = RefineryBlendSourceLedger.fromBatch(
          new String[] {"A", "B", "C"}, batch);
      System.out.printf("source_identifiers = [%s]%n", String.join(", ", ledger.getSourceIdentifiers()));
      RefineryBlendSourceLedger.SourceReceipt[] receipts = ledger.getSourceReceipts();
      for (int i = 0; i < receipts.length; i++) {
        value("receipt." + i + ".source_index", receipts[i].getSourceIndex());
        System.out.printf("receipt.%d.identifier = %s%n", i, receipts[i].getSourceIdentifier());
        value("receipt." + i + ".mass_fraction", receipts[i].getMassFraction());
        value("receipt." + i + ".mass_kg", receipts[i].getMassKg());
        value("receipt." + i + ".specific_gravity", receipts[i].getSpecificGravity());
        value("receipt." + i + ".additive_volume_m3_at_60f",
            receipts[i].getAdditiveVolumeM3At60F());
        System.out.printf("receipt.%d.contributing = %s%n", i, receipts[i].isContributing());
      }
      RefineryBlendSourceLedger.SourceReceipt second = ledger.getSourceReceipt("B");
      value("lookup_b.mass_kg", second.getMassKg());
    });

    section("ledger_unknown_identifier", () ->
        RefineryBlendSourceLedger.fromBatch(new String[] {"A", "B", "C"}, batch)
            .getSourceReceipt("Z"));

    section("ledger_blank_identifier", () ->
        RefineryBlendSourceLedger.fromBatch(new String[] {"A", "", "C"}, batch));

    section("ledger_duplicate_identifier", () ->
        RefineryBlendSourceLedger.fromBatch(new String[] {"A", "B", "A"}, batch));

    section("ledger_padded_identifier", () ->
        RefineryBlendSourceLedger.fromBatch(new String[] {"A", " B", "C"}, batch));
  }
}

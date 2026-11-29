// The COMPSALT gypsum/anhydrite phase-boundary qualification.
//
//     javac -proc:none -cp neqsim-b40bb11.jar CalciumSulfateProbe.java
//     java -cp .:neqsim-b40bb11.jar CalciumSulfateProbe > captures/calcium_sulfate_probe.tsv
//
// The class reads only the system's temperature and pressure; the Ksp path is
// `CalcSaltSatauration` over the COMPSALT rows. The atmospheric answer is REJECTED on the
// class's own evidence envelope (41-43 C against about 60.445 C); that is the behaviour to
// reproduce, not repair.

import java.util.Locale;
import neqsim.thermo.system.SystemSrkEos;
import neqsim.thermodynamicoperations.ThermodynamicOperations;
import neqsim.thermodynamicoperations.flashops.saturationops.CalciumSulfatePhaseBoundaryQualification;

public class CalciumSulfateProbe {
  private static final double[][] STATES = {
      {298.15, 1.01325},
      {313.15, 1.01325},
      {313.15, 1.0},
      {313.15, 1.03},
      {313.15, 500.0}};

  public static void main(String[] args) {
    for (int state = 0; state < STATES.length; state++) {
      double[] row = STATES[state];
      CalciumSulfatePhaseBoundaryQualification qualification =
          new ThermodynamicOperations(new SystemSrkEos(row[0], row[1])).qualifyCalciumSulfatePhaseBoundary();
      print(String.format(Locale.ROOT, "state_%02d", state), qualification);
    }
  }

  private static void print(String tag, CalciumSulfatePhaseBoundaryQualification q) {
    line(tag + "_evaluatedTemperature_K", q.getEvaluatedTemperatureKelvin());
    line(tag + "_evaluatedPressure_bara", q.getEvaluatedPressureBara());
    line(tag + "_predictedPureWaterTransition_C", q.getPredictedPureWaterTransitionCelsius());
    line(tag + "_predictedPureWaterTransitionAtEvaluatedPressure_C",
        q.getPredictedPureWaterTransitionAtEvaluatedPressureCelsius());
    line(tag + "_requiredWaterActivityAt25C", q.getRequiredWaterActivityAt25Celsius());
    line(tag + "_requiredWaterActivityAt40C", q.getRequiredWaterActivityAt40Celsius());
    line(tag + "_anhydriteLumpedVolume_cm3_per_mol", q.getAnhydriteLumpedReactionVolumeCm3PerMol());
    line(tag + "_gypsumLumpedVolume_cm3_per_mol", q.getGypsumLumpedReactionVolumeCm3PerMol());
    line(tag + "_anhydriteCrystallographicVolume_cm3_per_mol",
        q.getAnhydriteCrystallographicMolarVolumeCm3PerMol());
    line(tag + "_gypsumCrystallographicVolume_cm3_per_mol",
        q.getGypsumCrystallographicMolarVolumeCm3PerMol());
    line(tag + "_liquidWaterReferenceVolume_cm3_per_mol",
        q.getLiquidWaterReferenceMolarVolumeCm3PerMol());
    line(tag + "_crystallographicTransitionVolume_cm3_per_mol",
        q.getCrystallographicTransitionReactionVolumeCm3PerMol());
    line(tag + "_compsaltTransitionVolume_cm3_per_mol",
        q.getCompsaltTransitionReactionVolumeCm3PerMol());
    line(tag + "_transitionVolumeDifference_cm3_per_mol",
        q.getTransitionReactionVolumeDifferenceCm3PerMol());
    line(tag + "_transitionVolumeRatio", q.getTransitionReactionVolumeRatio());
    line(tag + "_anhydriteLogKspPressureCorrection", q.getAnhydriteLogKspPressureCorrection());
    line(tag + "_gypsumLogKspPressureCorrection", q.getGypsumLogKspPressureCorrection());
    line(tag + "_aqueousSpeciesVolumeResolved", q.isAqueousSpeciesVolumeResolved() ? 1 : 0);
    line(tag + "_independentAqueousPressureEvidence", q.hasIndependentAqueousPressureEvidence() ? 1 : 0);
    line(tag + "_aqueousEvidenceRowAudited",
        CalciumSulfatePhaseBoundaryQualification.isAqueousPressureEvidenceRowAudited() ? 1 : 0);
    line(tag + "_aqueousDensityModelQualified",
        CalciumSulfatePhaseBoundaryQualification.isAqueousPressureDensityModelQualified() ? 1 : 0);
    line(tag + "_aqueousResponseQualified",
        CalciumSulfatePhaseBoundaryQualification.isAqueousPressureResponseQualified() ? 1 : 0);
    line(tag + "_aqueousLimitingVolumeResolved", q.isAqueousLimitingVolumeEvidenceResolved() ? 1 : 0);
    line(tag + "_highPressureQualified", q.isHighPressureQualified() ? 1 : 0);
    line(tag + "_pureWaterEnvelopePass", q.isPureWaterEnvelopePass() ? 1 : 0);
    line(tag + "_sodiumChloride25CEnvelopePass", q.isSodiumChloride25CEnvelopePass() ? 1 : 0);
    line(tag + "_sodiumChloride40CEnvelopePass", q.isSodiumChloride40CEnvelopePass() ? 1 : 0);
    line(tag + "_referencePressureEnvelopePass", q.isReferencePressureEnvelopePass() ? 1 : 0);
    line(tag + "_publicationReady", q.isPublicationReady() ? 1 : 0);
    line(tag + "_anhydriteCrystallographyDoi", q.getAnhydriteCrystallographyDoi());
    line(tag + "_gypsumCrystallographyDoi", q.getGypsumCrystallographyDoi());
    line(tag + "_waterDensityReferenceDoi", q.getWaterDensityReferenceDoi());
    line(tag + "_aqueousPressureEvidenceDoi", q.getAqueousPressureEvidenceDoi());
    line(tag + "_aqueousPressureEvidenceLicenseUri", q.getAqueousPressureEvidenceLicenseUri());
    line(tag + "_aqueousLimitingVolumeLineageDoi", q.getAqueousLimitingVolumeLineageDoi());
    line(tag + "_highPressureLineageDoi", q.getHighPressureLineageDoi());
    line(tag + "_evidenceDoi", q.getEvidenceDoi());
    line(tag + "_primaryLineageDoi", q.getPrimaryLineageDoi());
    line(tag + "_evidenceLicense", q.getEvidenceLicense());
    line(tag + "_decision", q.getDecision());
    line(tag + "_diagnostic", q.formatDiagnostic());
    line(tag + "_limitations", String.join(" | ", q.getLimitations()));
  }

  private static void line(String key, double value) {
    System.out.printf(Locale.ROOT, "%s\t%.17g%n", key, value);
  }

  private static void line(String key, String value) {
    System.out.printf(Locale.ROOT, "%s\t%s%n", key, value);
  }
}

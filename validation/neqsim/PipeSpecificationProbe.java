// Pipe schedule lookup, for the `process.pipe_specification` id.
//
//     javac -proc:none -cp neqsim-d9957c3.jar PipeSpecificationProbe.java
//     java -cp .:neqsim-d9957c3.jar PipeSpecificationProbe > captures/pipe_specification_probe.tsv
//
// `PipeBeggsAndBrills.setPipeSpecification(double, String)` reads PIPEDATA through H2:
// the row is selected by the nominal size in inches and the wall thickness from the
// column named by the schedule. Every supplied cell is probed, then the refusals the
// pinned class makes (non-positive/non-finite size, blank/unknown/protected schedule,
// an empty schedule cell and a near-miss size). Output is tab-separated.

import neqsim.process.equipment.pipeline.PipeBeggsAndBrills;
import java.util.Locale;

public class PipeSpecificationProbe {
  static final double[] SIZES = {
    0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0,
    14.0, 16.0, 18.0, 20.0, 24.0, 26.0, 28.0, 30.0, 32.0, 36.0, 40.0
  };
  static final String[] SCHEDULES = {
    "ED202", "LD201", "ES301", "BD20A", "BT75A", "DD20A", "FD201", "FD20X",
    "FD772", "GC20A", "GD20X", "GD22A", "TS31A", "BC21A"
  };

  public static void main(String[] args) {
    System.out.println("label\tnominal_diameter_in\tschedule\tstatus\tinside_diameter_m\twall_thickness_m\terror_type\tmessage");
    for (double size : SIZES) {
      for (String schedule : SCHEDULES) {
        attempt(sizeLabel(size) + "__" + schedule.toLowerCase(Locale.ROOT), size, schedule);
      }
    }
    attempt("lowercase_schedule", 8.0, "ld201");
    attempt("trimmed_schedule", 8.0, "  LD201  ");
    attempt("zero_diameter", 0.0, "LD201");
    attempt("negative_diameter", -1.0, "LD201");
    attempt("nan_diameter", Double.NaN, "LD201");
    attempt("positive_infinite_diameter", Double.POSITIVE_INFINITY, "LD201");
    attempt("negative_infinite_diameter", Double.NEGATIVE_INFINITY, "LD201");
    attempt("blank_schedule", 8.0, "");
    attempt("whitespace_schedule", 8.0, "   ");
    attempt("unknown_schedule", 8.0, "XYZ");
    attempt("id_schedule", 8.0, "ID");
    attempt("size_schedule", 8.0, "Size");
    attempt("od_schedule", 8.0, "OD");
    attempt("empty_size_5", 5.0, "LD201");
    attempt("empty_size_26", 26.0, "LD201");
    attempt("near_miss_size", 6.0000001, "LD201");
  }

  static String sizeLabel(double size) {
    String s = Double.toString(size);
    return "size_" + s.replace('.', '_');
  }

  static void attempt(String label, double nominalDiameter, String schedule) {
    try {
      PipeBeggsAndBrills pipe = new PipeBeggsAndBrills("probe");
      pipe.setPipeSpecification(nominalDiameter, schedule);
      System.out.println(label + "\t" + Double.toString(nominalDiameter) + "\t" + schedule
          + "\tok\t" + Double.toString(pipe.getDiameter()) + "\t" + Double.toString(pipe.getThickness())
          + "\t\t");
    } catch (RuntimeException ex) {
      String message = String.valueOf(ex.getMessage()).replace('\t', ' ').replace('\n', ' ').replace('\r', ' ');
      System.out.println(label + "\t" + Double.toString(nominalDiameter) + "\t" + schedule
          + "\trefused\t\t\t" + ex.getClass().getName() + "\t" + message);
    }
  }
}

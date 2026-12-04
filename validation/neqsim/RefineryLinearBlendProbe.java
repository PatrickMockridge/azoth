// The refinery linear blend optimiser, as NeqSim computes it, and the optimal face's size.
//
// `RefineryLinearBlendOptimizer.optimizeMinimumCost` builds a Commons Math `SimplexSolver`
// problem: non-negative source mass fractions summing to one, API in a closed band, sulfur
// and nitrogen upper bounds, the Refutas number in a closed band, minimising unit cost. A
// simplex answer is a vertex; this probe also enumerates the active-constraint subsets with
// its own tiny Gaussian solve, so the capture says whether that vertex is the *only* optimum.
// A degenerate face has more than one, and no fraction may be pinned on it.
//
//   javac -proc:none -cp /path/to/neqsim-588eeac.jar RefineryLinearBlendProbe.java
//   java -cp .:/path/to/neqsim-588eeac.jar RefineryLinearBlendProbe > captures/refinery_linear_blend_probe.tsv

import java.util.ArrayList;
import java.util.List;
import neqsim.thermo.characterization.RefineryLinearBlendOptimizer;
import org.apache.commons.math3.optim.MaxIter;
import org.apache.commons.math3.optim.PointValuePair;
import org.apache.commons.math3.optim.linear.LinearConstraint;
import org.apache.commons.math3.optim.linear.LinearConstraintSet;
import org.apache.commons.math3.optim.linear.LinearObjectiveFunction;
import org.apache.commons.math3.optim.linear.NoFeasibleSolutionException;
import org.apache.commons.math3.optim.linear.NonNegativeConstraint;
import org.apache.commons.math3.optim.linear.Relationship;
import org.apache.commons.math3.optim.linear.SimplexSolver;
import org.apache.commons.math3.optim.nonlinear.scalar.GoalType;

public class RefineryLinearBlendProbe {

  private static final double FRACTION_TOLERANCE = 1.0e-9;
  private static final double PROPERTY_TOLERANCE = 1.0e-9;
  private static final double OBJECTIVE_TOLERANCE = 1.0e-12;

  /** One constraint row: coefficients, right-hand side, and the relation at the boundary. */
  private record Row(double[] coefficients, double rhs, Relationship relation) {}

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

  private static double apiGravity(double specificGravity) {
    return 141.5 / specificGravity - 131.5;
  }

  private static double blendingNumber(double cSt) {
    return 14.534 * Math.log(Math.log(cSt + 0.8)) + 10.975;
  }

  /** Gaussian elimination with partial pivoting; null when singular. */
  private static double[] solve(double[][] matrix, double[] rhs) {
    int n = rhs.length;
    double[][] a = new double[n][n + 1];
    for (int i = 0; i < n; i++) {
      System.arraycopy(matrix[i], 0, a[i], 0, n);
      a[i][n] = rhs[i];
    }
    for (int column = 0; column < n; column++) {
      int pivot = column;
      for (int row = column + 1; row < n; row++) {
        if (Math.abs(a[row][column]) > Math.abs(a[pivot][column])) {
          pivot = row;
        }
      }
      if (Math.abs(a[pivot][column]) < 1.0e-14) {
        return null;
      }
      double[] swap = a[column];
      a[column] = a[pivot];
      a[pivot] = swap;
      for (int row = column + 1; row < n; row++) {
        double factor = a[row][column] / a[column][column];
        for (int k = column; k <= n; k++) {
          a[row][k] -= factor * a[column][k];
        }
      }
    }
    double[] answer = new double[n];
    for (int row = n - 1; row >= 0; row--) {
      double sum = a[row][n];
      for (int k = row + 1; k < n; k++) {
        sum -= a[row][k] * answer[k];
      }
      answer[row] = sum / a[row][row];
    }
    return answer;
  }

  private static Row[] rows(double[] api, double[] sulfur, double[] nitrogen, double[] number,
      double minApi, double maxApi, double maxSulfur, double maxNitrogen, double minNumber,
      double maxNumber) {
    int n = api.length;
    List<Row> rows = new ArrayList<>();
    rows.add(new Row(ones(n), 1.0, Relationship.EQ));
    rows.add(new Row(api, minApi, Relationship.GEQ));
    rows.add(new Row(api, maxApi, Relationship.LEQ));
    rows.add(new Row(sulfur, maxSulfur, Relationship.LEQ));
    rows.add(new Row(nitrogen, maxNitrogen, Relationship.LEQ));
    rows.add(new Row(number, minNumber, Relationship.GEQ));
    rows.add(new Row(number, maxNumber, Relationship.LEQ));
    for (int i = 0; i < n; i++) {
      double[] unit = new double[n];
      unit[i] = 1.0;
      rows.add(new Row(unit, 0.0, Relationship.GEQ));
    }
    return rows.toArray(new Row[0]);
  }

  private static double[] ones(int n) {
    double[] values = new double[n];
    java.util.Arrays.fill(values, 1.0);
    return values;
  }

  private static boolean satisfies(Row row, double[] point) {
    double total = 0.0;
    for (int i = 0; i < point.length; i++) {
      total += row.coefficients()[i] * point[i];
    }
    double tolerance = PROPERTY_TOLERANCE * Math.max(1.0, Math.abs(row.rhs()));
    return switch (row.relation()) {
      case EQ -> Math.abs(total - row.rhs()) <= tolerance;
      case GEQ -> total >= row.rhs() - tolerance;
      case LEQ -> total <= row.rhs() + tolerance;
    };
  }

  /** The point on the active subset, normalised, or null when it is not a feasible vertex. */
  private static double[] vertex(Row[] rows, int[] active, int n) {
    double[][] matrix = new double[n][n];
    double[] rhs = new double[n];
    for (int i = 0; i < n; i++) {
      Row row = rows[active[i]];
      System.arraycopy(row.coefficients(), 0, matrix[i], 0, n);
      rhs[i] = row.rhs();
    }
    double[] point = solve(matrix, rhs);
    if (point == null) {
      return null;
    }
    double sum = 0.0;
    for (int i = 0; i < n; i++) {
      if (!Double.isFinite(point[i]) || point[i] < -1.0e-12) {
        return null;
      }
      point[i] = Math.max(0.0, point[i]);
      sum += point[i];
    }
    if (!Double.isFinite(sum) || Math.abs(sum - 1.0) > FRACTION_TOLERANCE) {
      return null;
    }
    for (int i = 0; i < n; i++) {
      point[i] /= sum;
    }
    for (Row row : rows) {
      if (!satisfies(row, point)) {
        return null;
      }
    }
    return point;
  }

  private static double objective(double[] costs, double[] point) {
    double total = 0.0;
    for (int i = 0; i < costs.length; i++) {
      total += costs[i] * point[i];
    }
    return total;
  }

  /** Enumerate every vertex, count the optimal ones, and report the lowest-mask optimum. */
  private static void enumerate(String label, Row[] rows, double[] costs) {
    int n = costs.length;
    int rowCount = rows.length;
    int[] active = new int[n];
    double best = Double.POSITIVE_INFINITY;
    int bestMask = -1;
    double[] bestPoint = null;
    int optimal = 0;
    int vertices = 0;

    int combinations = 1 << rowCount;
    for (int mask = 0; mask < combinations; mask++) {
      if (Integer.bitCount(mask) != n) {
        continue;
      }
      int index = 0;
      for (int bit = 0; bit < rowCount; bit++) {
        if ((mask & (1 << bit)) != 0) {
          active[index++] = bit;
        }
      }
      double[] point = vertex(rows, active, n);
      if (point == null) {
        continue;
      }
      vertices++;
      double value = objective(costs, point);
      if (value < best - OBJECTIVE_TOLERANCE) {
        best = value;
        bestMask = mask;
        bestPoint = point;
      }
    }
    // A second pass counts the **distinct** vertices on the optimal face; `best` is now
    // known. An active subset over-counts a vertex that more than one subset names, which is
    // the degeneracy this count exists to detect, so points within tolerance are one.
    List<double[]> optimalPoints = new ArrayList<>();
    for (int mask = 0; mask < combinations; mask++) {
      if (Integer.bitCount(mask) != n) {
        continue;
      }
      int index = 0;
      for (int bit = 0; bit < rowCount; bit++) {
        if ((mask & (1 << bit)) != 0) {
          active[index++] = bit;
        }
      }
      double[] point = vertex(rows, active, n);
      if (point == null
          || Math.abs(objective(costs, point) - best)
              > OBJECTIVE_TOLERANCE * Math.max(1.0, Math.abs(best))) {
        continue;
      }
      boolean seen = false;
      for (double[] other : optimalPoints) {
        boolean same = true;
        for (int i = 0; i < n; i++) {
          if (Math.abs(point[i] - other[i]) > PROPERTY_TOLERANCE) {
            same = false;
            break;
          }
        }
        if (same) {
          seen = true;
          break;
        }
      }
      if (!seen) {
        optimalPoints.add(point);
      }
    }
    optimal = optimalPoints.size();

    System.out.printf("=== %s%n", label);
    value("vertex_count", vertices);
    value("optimal_vertex_count", optimal);
    System.out.printf("unique_optimum = %s%n", optimal == 1);
    if (bestPoint == null) {
      System.out.println("no_vertex = true");
    } else {
      vector("lowest_mask_vertex", bestPoint);
      value("lowest_mask_objective", best);
      System.out.printf("lowest_mask = %d%n", bestMask);
    }
  }

  private static void run(String label, double[] costs, double[] specificGravity, double[] sulfur,
      double[] nitrogen, double[] viscosityCSt, double temperatureCelsius, double minApi,
      double maxApi, double maxSulfur, double maxNitrogen, double minViscosityCSt,
      double maxViscosityCSt) {
    int n = costs.length;
    double[] api = new double[n];
    double[] number = new double[n];
    List<LinearConstraint> constraints = new ArrayList<>();
    constraints.add(new LinearConstraint(ones(n), Relationship.EQ, 1.0));
    for (int i = 0; i < n; i++) {
      api[i] = apiGravity(specificGravity[i]);
      number[i] = blendingNumber(viscosityCSt[i]);
    }
    constraints.add(new LinearConstraint(api, Relationship.GEQ, minApi));
    constraints.add(new LinearConstraint(api, Relationship.LEQ, maxApi));
    constraints.add(new LinearConstraint(sulfur, Relationship.LEQ, maxSulfur));
    constraints.add(new LinearConstraint(nitrogen, Relationship.LEQ, maxNitrogen));
    constraints.add(new LinearConstraint(number, Relationship.GEQ, blendingNumber(minViscosityCSt)));
    constraints.add(new LinearConstraint(number, Relationship.LEQ, blendingNumber(maxViscosityCSt)));

    System.out.printf("=== %s%n", label);
    try {
      PointValuePair optimum = new SimplexSolver().optimize(new MaxIter(1000),
          new LinearObjectiveFunction(costs, 0.0), new LinearConstraintSet(constraints),
          GoalType.MINIMIZE, new NonNegativeConstraint(true));
      vector("solver_point", optimum.getPoint());
      value("solver_objective", optimum.getValue());
      double[] fractions = optimum.getPoint().clone();
      double sum = 0.0;
      for (int i = 0; i < n; i++) {
        fractions[i] = Math.max(0.0, fractions[i]);
        sum += fractions[i];
      }
      for (int i = 0; i < n; i++) {
        fractions[i] /= sum;
      }
      RefineryLinearBlendOptimizer.Result result =
          RefineryLinearBlendOptimizer.optimizeMinimumCost(costs, specificGravity, sulfur,
              nitrogen, viscosityCSt, temperatureCelsius, minApi, maxApi, maxSulfur,
              maxNitrogen, minViscosityCSt, maxViscosityCSt);
      vector("reference.source_mass_fraction", result.getSourceMassFractions());
      value("reference.unit_cost_per_mass", result.getUnitCostPerMass());
      value("reference.specific_gravity", result.getAssayBlend().getSpecificGravity());
      value("reference.api_gravity", result.getAssayBlend().getApiGravity());
      value("reference.sulfur_mass_fraction", result.getAssayBlend().getSulfurMassFraction());
      value("reference.nitrogen_mass_fraction", result.getAssayBlend().getNitrogenMassFraction());
      value("reference.kinematic_viscosity_cst",
          result.getViscosityBlend().getKinematicViscosityCSt());
      value("receipt.api_lower_margin", result.getQualityConstraintReceipt().getApiLowerMargin());
      value("receipt.api_upper_margin", result.getQualityConstraintReceipt().getApiUpperMargin());
      value("receipt.sulfur_margin", result.getQualityConstraintReceipt().getSulfurMargin());
      value("receipt.nitrogen_margin", result.getQualityConstraintReceipt().getNitrogenMargin());
      value("receipt.viscosity_lower_margin_cst",
          result.getQualityConstraintReceipt().getViscosityLowerMarginCSt());
      value("receipt.viscosity_upper_margin_cst",
          result.getQualityConstraintReceipt().getViscosityUpperMarginCSt());
      System.out.printf("receipt.min_api_binding = %s%n",
          result.getQualityConstraintReceipt().isMinimumApiGravityBinding());
      System.out.printf("receipt.max_api_binding = %s%n",
          result.getQualityConstraintReceipt().isMaximumApiGravityBinding());
      System.out.printf("receipt.sulfur_binding = %s%n",
          result.getQualityConstraintReceipt().isSulfurBinding());
      System.out.printf("receipt.nitrogen_binding = %s%n",
          result.getQualityConstraintReceipt().isNitrogenBinding());
      System.out.printf("receipt.min_viscosity_binding = %s%n",
          result.getQualityConstraintReceipt().isMinimumViscosityBinding());
      System.out.printf("receipt.max_viscosity_binding = %s%n",
          result.getQualityConstraintReceipt().isMaximumViscosityBinding());
    } catch (NoFeasibleSolutionException e) {
      System.out.println("refused = no feasible refinery blend satisfies the quality constraints");
    } catch (RuntimeException e) {
      System.out.printf("refused = %s%n", e.getMessage());
    }

    Row[] rows = rows(api, sulfur, nitrogen, number, minApi, maxApi, maxSulfur, maxNitrogen,
        blendingNumber(minViscosityCSt), blendingNumber(maxViscosityCSt));
    enumerate(label, rows, costs);
    System.out.println();
  }

  public static void main(String[] args) {
    run("three_sources_unique", new double[] {3.0, 1.0, 2.0},
        new double[] {0.85, 0.90, 0.95}, new double[] {0.005, 0.010, 0.030},
        new double[] {0.0005, 0.0010, 0.0020}, new double[] {3.0, 8.0, 20.0}, 40.0, 20.0, 40.0,
        0.020, 0.0015, 2.5, 15.0);

    run("four_sources_active_viscosity", new double[] {4.0, 3.0, 2.0, 1.0},
        new double[] {0.82, 0.86, 0.90, 0.94}, new double[] {0.002, 0.008, 0.015, 0.025},
        new double[] {0.0002, 0.0008, 0.0012, 0.0020}, new double[] {2.5, 4.0, 10.0, 30.0},
        40.0, 15.0, 45.0, 0.020, 0.0015, 2.5, 6.0);

    run("api_bound", new double[] {3.0, 1.0, 2.0}, new double[] {0.85, 0.90, 0.95},
        new double[] {0.005, 0.010, 0.030}, new double[] {0.0005, 0.0010, 0.0020},
        new double[] {3.0, 8.0, 20.0}, 40.0, 33.0, 34.0, 0.020, 0.0015, 2.5, 15.0);

    run("infeasible_sulfur", new double[] {3.0, 1.0, 2.0}, new double[] {0.85, 0.90, 0.95},
        new double[] {0.005, 0.010, 0.030}, new double[] {0.0005, 0.0010, 0.0020},
        new double[] {3.0, 8.0, 20.0}, 40.0, 20.0, 40.0, 0.001, 0.0015, 2.5, 15.0);

    run("degenerate_equal_costs", new double[] {1.0, 1.0}, new double[] {0.85, 0.90},
        new double[] {0.005, 0.010}, new double[] {0.0005, 0.0010}, new double[] {3.0, 5.0}, 40.0,
        0.0, 60.0, 0.020, 0.0015, 2.5, 30.0);
  }
}

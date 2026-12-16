// The extended component database: NeqSimDataBase.useExtendedComponentDatabase(true), the
// includeMissingStandardComponents() synchronisation it applies, and the component values
// the extended rows carry.
//
// A capture, not a test: run it against the pinned jar and commit what it prints.
//   javac -proc:none -cp neqsim-d9957c3.jar ExtendedComponentDatabaseProbe.java
//   java -cp .:neqsim-d9957c3.jar ExtendedComponentDatabaseProbe \
//     > captures/extended_component_database_probe.tsv

import java.sql.ResultSet;
import java.util.ArrayList;
import java.util.List;
import neqsim.thermo.component.Component;
import neqsim.thermo.component.ComponentSrk;
import neqsim.util.database.NeqSimDataBase;

public class ExtendedComponentDatabaseProbe {

  private static final String[] NAMES = {
    "glucose",
    "nC16",
    "Cl-",
    "Na+",
    "MDEA+",
    "hso4-",
    "methane",
    "H2S",
    "acetone",
    "ammonia",
    "MDEA",
    "piperazine",
    "m-xylene",
    "cis-4-octene",
    "trans-4-methyl-2-pentene"
  };

  private static void text(String key, String value) {
    String clean = value == null ? "<null>" : value.replace("\t", " ").replace("\n", " ");
    System.out.printf("%s = %s%n", key, clean);
  }

  private static void row(String key, double value) {
    System.out.printf("%s = %.15g%n", key, value);
  }

  private static List<String> standardNames(String where) throws Exception {
    List<String> names = new ArrayList<>();
    try (NeqSimDataBase database = new NeqSimDataBase();
        ResultSet dataSet = database.getResultSet("SELECT NAME FROM comp WHERE " + where)) {
      while (dataSet.next()) {
        names.add(dataSet.getString("NAME"));
      }
    }
    return names;
  }

  private static void report(String mode, String name) {
    System.out.printf("%s.%s.begin = 1%n", mode, name.replace(" ", "_"));
    try {
      Component c = new ComponentSrk(name, 1.0, 1.0, 0);
      text("name", c.getComponentName());
      text("cas", c.getCASnumber());
      text("formula", c.getFormulae());
      text("type", c.getComponentType());
      text("reference_state", c.getReferenceStateType());
      text("association_scheme", c.getAssociationScheme());
      row("association_sites", c.getNumberOfAssociationSites());
      row("molar_mass_g_per_mol", c.getMolarMass() * 1000.0);
      row("tc_k", c.getTC());
      row("pc_bara", c.getPC());
      row("acentric_factor", c.getAcentricFactor());
      row("normal_boiling_point_k", c.getNormalBoilingPoint());
      row("normal_liquid_density_g_per_cm3", c.getNormalLiquidDensity());
      row("standard_density", c.getStandardDensity());
      row("critical_volume_cm3_per_mol", c.getCriticalVolume());
      row("critical_viscosity", c.getCriticalViscosity());
      row("viscosity_correction_factor", c.getViscosityCorrectionFactor());
      row("volume_correction", c.getVolumeCorrection());
      row("volume_correction_t", c.getVolumeCorrectionT());
      row("racket_z", c.getRacketZ());
      row("racket_z_cpa", c.getRacketZCPA());
      row("lennard_jones_diameter_angstrom", c.getLennardJonesMolecularDiameter());
      row("lennard_jones_energy_k", c.getLennardJonesEnergyParameter());
      row("spherical_core_radius", c.getSphericalCoreRadius());
      row("liqvisc_model", c.getLiquidViscosityModel());
      row("liqvisc1", c.getLiquidViscosityParameter(0));
      row("liqvisc2", c.getLiquidViscosityParameter(1));
      row("liqvisc3", c.getLiquidViscosityParameter(2));
      row("liqvisc4", c.getLiquidViscosityParameter(3));
      row("liquid_conductivity1", c.getLiquidConductivityParameter(0));
      row("liquid_conductivity2", c.getLiquidConductivityParameter(1));
      row("liquid_conductivity3", c.getLiquidConductivityParameter(2));
      row("parachor", c.getParachorParameter());
      row("heat_of_fusion_j_per_mol", c.getHeatOfFusion());
      row("triple_point_density", c.getTriplePointDensity());
      row("triple_point_pressure", c.getTriplePointPressure());
      row("triple_point_temperature_k", c.getTriplePointTemperature());
      row("melting_point_temperature_k", c.getMeltingPointTemperature());
      row("enthalpy_formation_j_per_mol", c.getIdealGasEnthalpyOfFormation());
      row("gibbs_formation_j_per_mol", c.getGibbsEnergyOfFormation());
      row("absolute_entropy_j_per_mol_k", c.getIdealGasAbsoluteEntropy());
      row("formation_enthalpy_source", c.getFormationEnthalpySource() == null ? 0.0 : 1.0);
      text("formation_enthalpy_source_text", c.getFormationEnthalpySource());
      row("href_j_per_mol", c.getReferenceEnthalpy());
      row("hsub_j_per_mol", c.getHsub());
      row("cp_a", c.getCpA());
      row("cp_b", c.getCpB());
      row("cp_c", c.getCpC());
      row("cp_d", c.getCpD());
      row("cp_e", c.getCpE());
      row("antoine_vapour_pressure_300k", c.getAntoineVaporPressure(300.0));
      row("heat_of_vaporization_300k", c.getPureComponentHeatOfVaporization(300.0));
      row("pure_cp_solid_250k", c.getPureComponentCpSolid(250.0));
      row("pure_cp_liquid_250k", c.getPureComponentCpLiquid(250.0));
      row("solid_vapour_pressure_250k", c.getSolidVaporPressure(250.0));
      row("ionic_charge", c.getIonicCharge());
      row("debye_dipole_moment", c.getDebyeDipoleMoment());
      row("m_saft", c.getmSAFTi());
      row("sigma_saft_angstrom", c.getSigmaSAFTi() * 1.0e10);
      row("epsik_saft", c.getEpsikSAFT());
      row("m_saft_vr_mie", c.getmSAFTVRMie());
      row("sigma_saft_vr_mie_angstrom", c.getSigmaSAFTVRMie() * 1.0e10);
      row("epsik_saft_vr_mie", c.getEpsikSAFTVRMie());
      row("association_energy", c.getAssociationEnergy());
      row("association_volume", c.getAssociationVolume());
      row("association_energy_saft_vr_mie", c.getAssociationEnergySAFTVRMie());
      row("association_volume_saft_vr_mie", c.getAssociationVolumeSAFTVRMie());
      row("matcop1", c.getMatiascopemanParams(0));
      row("matcop2", c.getMatiascopemanParams(1));
      row("matcop3", c.getMatiascopemanParams(2));
      row("matcop_pr1", c.getMatiascopemanParamsPR()[0]);
      row("matcop_pr2", c.getMatiascopemanParamsPR()[1]);
      row("matcop_pr3", c.getMatiascopemanParamsPR()[2]);
      System.out.printf("%s.%s.error = none%n", mode, name.replace(" ", "_"));
    } catch (Throwable error) {
      System.out.printf("%s.%s.error = %s%n", mode, name.replace(" ", "_"),
          error.getClass().getSimpleName());
    }
    System.out.printf("%s.%s.end = 1%n", mode, name.replace(" ", "_"));
  }

  private static void antoineLine(String mode, String name) {
    try {
      Component c = new ComponentSrk(name, 1.0, 1.0, 0);
      System.out.printf("%s.antoine.%s = %s|%.15g|%.15g|%.15g%n", mode,
          name.replace(" ", "_"), c.getAntoineForm(), c.getAntoineVaporPressure(300.0),
          c.getAntoineVaporPressuredT(300.0), c.getAntoineVaporPressure(320.0));
    } catch (Throwable error) {
      System.out.printf("%s.antoine.%s.error = %s%n", mode, name.replace(" ", "_"),
          error.getClass().getSimpleName());
    }
  }

  public static void main(String[] args) throws Exception {
    // Standard mode first: the names the sync corrections touch.
    NeqSimDataBase.useExtendedComponentDatabase(false);
    List<String> noneNames = standardNames("AntoineVapPresLiqType='none'");
    List<String> sourceNames =
        standardNames("FORMATIONENTHALPYSOURCE IS NOT NULL AND FORMATIONENTHALPYSOURCE<>''");
    System.out.printf("standard.antoine_none_count = %d%n", noneNames.size());
    System.out.printf("standard.formation_source_count = %d%n", sourceNames.size());
    for (String name : NAMES) {
      report("standard", name);
    }

    NeqSimDataBase.useExtendedComponentDatabase(true);
    System.out.println("extended.switched = 1");
    for (String name : NAMES) {
      report("extended", name);
    }
    System.out.println("extended.antoine_corrections.begin = 1");
    for (String name : noneNames) {
      antoineLine("extended", name);
    }
    for (String name : new String[] {"acetone", "ammonia", "H2S"}) {
      antoineLine("extended", name);
    }
    System.out.println("extended.antoine_corrections.end = 1");
    System.out.println("extended.formation_corrections.begin = 1");
    for (String name : sourceNames) {
      try {
        Component c = new ComponentSrk(name, 1.0, 1.0, 0);
        System.out.printf("extended.formation.%s = %.15g|%s%n", name.replace(" ", "_"),
            c.getIdealGasEnthalpyOfFormation(),
            String.valueOf(c.getFormationEnthalpySource()).replace("\t", " "));
      } catch (Throwable error) {
        System.out.printf("extended.formation.%s.error = %s%n", name.replace(" ", "_"),
            error.getClass().getSimpleName());
      }
    }
    System.out.println("extended.formation_corrections.end = 1");

    NeqSimDataBase.useExtendedComponentDatabase(false);
    System.out.println("standard.restored = 1");
    report("restored", "glucose");
    report("restored", "nC16");
    report("restored", "hso4-");
    System.out.println();
  }
}

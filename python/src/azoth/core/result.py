"""The result shapes: the generated dataclasses, and the hand-written parts they are built from.

The 194 result classes are in :mod:`azoth.core.result_gen`, emitted by
``tools/gen_python_result.py`` from three declarations - ``CalcResult::FIELDS`` for the fields and
their order, the transport's Rust type beside the spec's declared unit for each annotation, and the
spec's own ``description`` for each doc. The rows a ``record_list`` output returns are in
:mod:`azoth.core.record_outputs_gen`, emitted the same way. The enums those classes annotate and
the ``_HasWarnings`` mixin they inherit are in :mod:`azoth.core.result_base`, where they are
written by hand.

**The split is what breaks a cycle.** A generated module cannot import the file that re-exports it,
so the base has to live somewhere the generated file can reach without going through this one - the
arrangement :mod:`azoth.core.bridge_support` makes for the Rust bridge.

This module stays the import site for both, so ``from azoth.core.result import FlowRegime`` and
``from azoth.core.result import HaalandResult`` are unchanged.
"""

from __future__ import annotations

from azoth.core.record_outputs_gen import *  # noqa: F403
from azoth.core.result_base import LAMINAR_MAX as LAMINAR_MAX
from azoth.core.result_base import TURBULENT_MIN as TURBULENT_MIN
from azoth.core.result_base import AlarpVerdict as AlarpVerdict
from azoth.core.result_base import AlkalineMarginVerdict as AlkalineMarginVerdict
from azoth.core.result_base import AsphalteneComparisonConfidence as AsphalteneComparisonConfidence
from azoth.core.result_base import AsphalteneComparisonVerdict as AsphalteneComparisonVerdict
from azoth.core.result_base import AsphalteneOnsetKind as AsphalteneOnsetKind
from azoth.core.result_base import AsphalteneOnsetStatus as AsphalteneOnsetStatus
from azoth.core.result_base import AsphalteneRisk as AsphalteneRisk
from azoth.core.result_base import BeggsBrillRegime as BeggsBrillRegime
from azoth.core.result_base import BenchmarkConsensus as BenchmarkConsensus
from azoth.core.result_base import BenchmarkMethod as BenchmarkMethod
from azoth.core.result_base import BlowbyVerdict as BlowbyVerdict
from azoth.core.result_base import CompatibilitySeverity as CompatibilitySeverity
from azoth.core.result_base import CompatibilityVerdict as CompatibilityVerdict
from azoth.core.result_base import ConvergenceReason as ConvergenceReason
from azoth.core.result_base import CooldownVerdict as CooldownVerdict
from azoth.core.result_base import CorrosionSeverity as CorrosionSeverity
from azoth.core.result_base import DeadheadVerdict as DeadheadVerdict
from azoth.core.result_base import DeBoerRisk as DeBoerRisk
from azoth.core.result_base import EmulsionType as EmulsionType
from azoth.core.result_base import ErosionRiskLevel as ErosionRiskLevel
from azoth.core.result_base import FailureMode as FailureMode
from azoth.core.result_base import FeSMorphology as FeSMorphology
from azoth.core.result_base import FivLikelihood as FivLikelihood
from azoth.core.result_base import FlowRegime as FlowRegime
from azoth.core.result_base import FluidBasis as FluidBasis
from azoth.core.result_base import GoverningCriterion as GoverningCriterion
from azoth.core.result_base import HenryStatus as HenryStatus
from azoth.core.result_base import HydrateRiskLevel as HydrateRiskLevel
from azoth.core.result_base import HydrateStructure as HydrateStructure
from azoth.core.result_base import KentEisenbergAmineType as KentEisenbergAmineType
from azoth.core.result_base import MatrixLabel as MatrixLabel
from azoth.core.result_base import MultiflashSeedPath as MultiflashSeedPath
from azoth.core.result_base import NaphthenateRisk as NaphthenateRisk
from azoth.core.result_base import OpenDrainSeverity as OpenDrainSeverity
from azoth.core.result_base import OpenDrainStatus as OpenDrainStatus
from azoth.core.result_base import OpenDrainVerdict as OpenDrainVerdict
from azoth.core.result_base import OverallVerdict as OverallVerdict
from azoth.core.result_base import P002Criterion as P002Criterion
from azoth.core.result_base import PerformanceVerdict as PerformanceVerdict
from azoth.core.result_base import Phase as Phase
from azoth.core.result_base import PlusModel as PlusModel
from azoth.core.result_base import ReliefPhase as ReliefPhase
from azoth.core.result_base import RiStability as RiStability
from azoth.core.result_base import RootStructure as RootStructure
from azoth.core.result_base import RunawayVerdict as RunawayVerdict
from azoth.core.result_base import RuptureStatus as RuptureStatus
from azoth.core.result_base import SelfHeatingGeometry as SelfHeatingGeometry
from azoth.core.result_base import SelfHeatingVerdict as SelfHeatingVerdict
from azoth.core.result_base import SettleOutVerdict as SettleOutVerdict
from azoth.core.result_base import SpeciesPhase as SpeciesPhase
from azoth.core.result_base import SpeciesPressureModel as SpeciesPressureModel
from azoth.core.result_base import StabilityVerdict as StabilityVerdict
from azoth.core.result_base import Sts0131CheckType as Sts0131CheckType
from azoth.core.result_base import Sts0131PressureCategory as Sts0131PressureCategory
from azoth.core.result_base import Sts0131Severity as Sts0131Severity
from azoth.core.result_base import SupplyVerdict as SupplyVerdict
from azoth.core.result_base import TpMultiflashSeed as TpMultiflashSeed
from azoth.core.result_base import VacuumVerdict as VacuumVerdict
from azoth.core.result_base import _HasWarnings as _HasWarnings
from azoth.core.result_gen import *  # noqa: F403

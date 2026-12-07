"""The GERG-2008-H2 coefficient tables: the base tables with the class's post-setup
deltas.

``GERG2008H2.SetupGERG()`` calls the parent's setup and then
``setupImprovedHydrogenParameters()``, whose paper-notation assignments are
transformed by ``recalculateBinaryParameters()``. The values here are that post-setup
state, read from ``validation/neqsim/captures/gerg2008_h2_probe.tsv``; the raw block
is not re-derived. Model 7 (CH4-H2) is reassigned by the class with the values the
base already carries, so it has no delta at this pin.
"""

from __future__ import annotations

from azoth.eos.reference._gerg2008_kernel import BASE, Tables

_H2: Tables | None = None


def _copy_float(matrix: list[list[float]]) -> list[list[float]]:
    return [list(row) for row in matrix]


def _copy_int(matrix: list[list[int]]) -> list[list[int]]:
    return [list(row) for row in matrix]


def h2() -> Tables:
    """The GERG-2008-H2 table set."""
    global _H2
    if _H2 is None:
        tables = Tables(
            NCOMP=BASE.NCOMP,
            MM=list(BASE.MM),
            DC=list(BASE.DC),
            TC=list(BASE.TC),
            KPOL=list(BASE.KPOL),
            KEXP=list(BASE.KEXP),
            COIK=_copy_int(BASE.COIK),
            DOIK=_copy_int(BASE.DOIK),
            TOIK=_copy_float(BASE.TOIK),
            NOIK=_copy_float(BASE.NOIK),
            N0I=_copy_float(BASE.N0I),
            TH0I=_copy_float(BASE.TH0I),
            BVIJ=_copy_float(BASE.BVIJ),
            GVIJ=_copy_float(BASE.GVIJ),
            BTIJ=_copy_float(BASE.BTIJ),
            GTIJ=_copy_float(BASE.GTIJ),
            FIJ=_copy_float(BASE.FIJ),
            MNUMB=_copy_int(BASE.MNUMB),
            KPOLIJ=list(BASE.KPOLIJ),
            KEXPIJ=list(BASE.KEXPIJ),
            NIJK=_copy_float(BASE.NIJK),
            DIJK=_copy_int(BASE.DIJK),
            TIJK=_copy_float(BASE.TIJK),
            CIJK=_copy_float(BASE.CIJK),
            EIJK=_copy_float(BASE.EIJK),
            GIJK=_copy_float(BASE.GIJK),
            GAO=None,
            NH3_DEP=None,
        )

        # The fourteen hydrogen pairs, after ``recalculateBinaryParameters``.
        tables.BVIJ[1][15] = 0.9937932888202107
        tables.GVIJ[1][15] = 0.08287803472356926
        tables.BTIJ[1][15] = 1.050984602815511
        tables.GTIJ[1][15] = 108.48314667123476
        tables.BVIJ[2][15] = 0.9770299666508206
        tables.GVIJ[2][15] = 0.07190071642105164
        tables.BTIJ[2][15] = 0.9284121143056051
        tables.GTIJ[2][15] = 72.51195426311712
        tables.BVIJ[3][15] = 0.8070844071996828
        tables.GVIJ[3][15] = 0.08108606181157708
        tables.BTIJ[3][15] = 0.8948369293906548
        tables.GTIJ[3][15] = 169.0422229085349
        tables.BVIJ[4][15] = 0.9004424252849367
        tables.GVIJ[4][15] = 0.10625781250141546
        tables.BTIJ[4][15] = 0.978654491853145
        tables.GTIJ[4][15] = 183.9523143910181
        tables.BVIJ[5][15] = 0.9753284025472142
        tables.GVIJ[5][15] = 0.1290319861446431
        tables.BTIJ[5][15] = 1.005087706780472
        tables.GTIJ[5][15] = 245.27222207270884
        tables.BVIJ[6][15] = 1.0
        tables.GVIJ[6][15] = 0.16299608427714848
        tables.BTIJ[6][15] = 1.0
        tables.GTIJ[6][15] = 220.50350001797756
        tables.BVIJ[7][15] = 1.0
        tables.GVIJ[7][15] = 0.17348043590242543
        tables.BTIJ[7][15] = 1.0
        tables.GTIJ[7][15] = 298.06268048010406
        tables.BVIJ[8][15] = 1.0
        tables.GVIJ[8][15] = 0.18632565515429106
        tables.BTIJ[8][15] = 1.0
        tables.GTIJ[8][15] = 246.77000001909104
        tables.BVIJ[9][15] = 1.0
        tables.GVIJ[9][15] = 0.18896026252207213
        tables.BTIJ[9][15] = 1.0
        tables.GTIJ[9][15] = 251.44499998677858
        tables.BVIJ[10][15] = 1.0
        tables.GVIJ[10][15] = 0.2205117857350171
        tables.BTIJ[10][15] = 1.0
        tables.GTIJ[10][15] = 392.22714798045877
        tables.BVIJ[11][15] = 1.0
        tables.GVIJ[11][15] = 0.22728500945285313
        tables.BTIJ[11][15] = 1.0
        tables.GTIJ[11][15] = 424.3210919010731
        tables.BVIJ[12][15] = 1.0
        tables.GVIJ[12][15] = 0.2766100715748006
        tables.BTIJ[12][15] = 1.0
        tables.GTIJ[12][15] = 301.2549999629922
        tables.BVIJ[13][15] = 1.0
        tables.GVIJ[13][15] = 0.3097102960618724
        tables.BTIJ[13][15] = 1.0
        tables.GTIJ[13][15] = 313.87000000697026
        tables.BVIJ[14][15] = 2.874240043417658
        tables.GVIJ[14][15] = 0.4681387958644017
        tables.BTIJ[14][15] = 1.1338375626616122
        tables.GTIJ[14][15] = 577.2299862316896

        # The CH4-H2, N2-H2 and CO2-H2 departure flags and models.
        tables.FIJ[1][15] = 1.0
        tables.FIJ[2][15] = 1.0
        tables.FIJ[3][15] = 1.0
        tables.MNUMB[2][15] = 8
        tables.MNUMB[3][15] = 9

        # Model 8 (N2-H2).
        tables.KPOLIJ[8] = 4
        tables.KEXPIJ[8] = 4
        tables.DIJK[8][1] = 1
        tables.TIJK[8][1] = 0.5
        tables.CIJK[8][1] = 0.0
        tables.EIJK[8][1] = 0.0
        tables.GIJK[8][1] = 0.0
        tables.NIJK[8][1] = 0.115469943
        tables.DIJK[8][2] = 2
        tables.TIJK[8][2] = 1.0
        tables.CIJK[8][2] = 0.0
        tables.EIJK[8][2] = 0.0
        tables.GIJK[8][2] = 0.0
        tables.NIJK[8][2] = -0.282509987
        tables.DIJK[8][3] = 3
        tables.TIJK[8][3] = 0.75
        tables.CIJK[8][3] = 0.0
        tables.EIJK[8][3] = 0.0
        tables.GIJK[8][3] = 0.0
        tables.NIJK[8][3] = 0.041989239
        tables.DIJK[8][4] = 4
        tables.TIJK[8][4] = 2.5
        tables.CIJK[8][4] = 0.0
        tables.EIJK[8][4] = 0.0
        tables.GIJK[8][4] = 0.0
        tables.NIJK[8][4] = 0.043587315
        tables.DIJK[8][5] = 2
        tables.TIJK[8][5] = 2.5
        tables.CIJK[8][5] = -1.0
        tables.EIJK[8][5] = 0.5
        tables.GIJK[8][5] = 0.0
        tables.NIJK[8][5] = -0.235379238
        tables.DIJK[8][6] = 2
        tables.TIJK[8][6] = 3.5
        tables.CIJK[8][6] = -0.5
        tables.EIJK[8][6] = 0.0
        tables.GIJK[8][6] = 0.125
        tables.NIJK[8][6] = 0.295267356
        tables.DIJK[8][7] = 3
        tables.TIJK[8][7] = 1.5
        tables.CIJK[8][7] = -0.25
        tables.EIJK[8][7] = -0.25
        tables.GIJK[8][7] = 0.1875
        tables.NIJK[8][7] = -0.088131779
        tables.DIJK[8][8] = 1
        tables.TIJK[8][8] = 4.0
        tables.CIJK[8][8] = -0.75
        tables.EIJK[8][8] = 0.25
        tables.GIJK[8][8] = 0.0625
        tables.NIJK[8][8] = 0.068170879

        # Model 9 (CO2-H2).
        tables.KPOLIJ[9] = 4
        tables.KEXPIJ[9] = 4
        tables.DIJK[9][1] = 1
        tables.TIJK[9][1] = 0.25
        tables.CIJK[9][1] = 0.0
        tables.EIJK[9][1] = 0.0
        tables.GIJK[9][1] = 0.0
        tables.NIJK[9][1] = 0.387689831
        tables.DIJK[9][2] = 2
        tables.TIJK[9][2] = 1.125
        tables.CIJK[9][2] = 0.0
        tables.EIJK[9][2] = 0.0
        tables.GIJK[9][2] = 0.0
        tables.NIJK[9][2] = -0.674138583
        tables.DIJK[9][3] = 3
        tables.TIJK[9][3] = 0.5
        tables.CIJK[9][3] = 0.0
        tables.EIJK[9][3] = 0.0
        tables.GIJK[9][3] = 0.0
        tables.NIJK[9][3] = 0.093893736
        tables.DIJK[9][4] = 4
        tables.TIJK[9][4] = 2.0
        tables.CIJK[9][4] = 0.0
        tables.EIJK[9][4] = 0.0
        tables.GIJK[9][4] = 0.0
        tables.NIJK[9][4] = 0.078899518
        tables.DIJK[9][5] = 2
        tables.TIJK[9][5] = 3.0
        tables.CIJK[9][5] = -1.0
        tables.EIJK[9][5] = 0.5
        tables.GIJK[9][5] = 0.0
        tables.NIJK[9][5] = -0.413481533
        tables.DIJK[9][6] = 2
        tables.TIJK[9][6] = 4.0
        tables.CIJK[9][6] = -0.5
        tables.EIJK[9][6] = 0.0
        tables.GIJK[9][6] = 0.125
        tables.NIJK[9][6] = 0.518836202
        tables.DIJK[9][7] = 3
        tables.TIJK[9][7] = 2.0
        tables.CIJK[9][7] = -0.25
        tables.EIJK[9][7] = -0.25
        tables.GIJK[9][7] = 0.1875
        tables.NIJK[9][7] = -0.116925521
        tables.DIJK[9][8] = 1
        tables.TIJK[9][8] = 5.0
        tables.CIJK[9][8] = -0.75
        tables.EIJK[9][8] = 0.25
        tables.GIJK[9][8] = 0.0625
        tables.NIJK[9][8] = 0.089453488

        _H2 = tables
    return _H2

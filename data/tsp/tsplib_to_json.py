#!/usr/bin/env python3
"""
Convert TSPLIB .tsp files to JSON.

Mandatory fields in every output JSON:
  - name       : unique problem ID (file stem, takes priority over internal NAME)
  - best_known : integer optimal / best-known tour length

Optional fields (emitted only when the data is present in the source file):
  - comment         : free-text description from the .tsp header
  - internal_name   : original NAME field, only when it differs from the stem
  - coords          : node coordinates as {type, points} where:
                        - type   : one of "EUC_2D", "CEIL_2D", "ATT", "GEO"
                        - points : list of [x, y] vectors
  - distance_matrix : full N×N integer matrix, only for EXPLICIT instances
                      (i.e. the matrix is given directly in the file)

Fields deliberately omitted:
  - dimension        : trivially inferred from len(coords.points) or len(distance_matrix)
  - edge_weight_type : folded into coords.type; irrelevant for EXPLICIT instances

Performance note
----------------
For EXPLICIT instances the matrix is reconstructed from the raw token list
using NumPy (fast reshape / vectorised scatter), avoiding any O(N²) Python
loops.  Coordinate-based instances never trigger matrix computation at all.
"""

import json
import re
import sys
from pathlib import Path

import numpy as np

# ---------------------------------------------------------------------------
# Solutions file
# ---------------------------------------------------------------------------


def load_solutions(path: Path) -> dict[str, int]:
    """Parse 'name : value' lines; ignore parenthesised annotations."""
    solutions: dict[str, int] = {}
    if not path.exists():
        return solutions
    for line in path.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        m = re.match(r"^(\S+)\s*:\s*(\d+)", line)
        if m:
            solutions[m.group(1)] = int(m.group(2))
    return solutions


# ---------------------------------------------------------------------------
# TSPLIB file parser
# ---------------------------------------------------------------------------

_SECTION_KEYWORDS = {
    "NODE_COORD_SECTION",
    "EDGE_WEIGHT_SECTION",
    "DISPLAY_DATA_SECTION",
    "TOUR_SECTION",
    "FIXED_EDGES_SECTION",
    "DEPOT_SECTION",
}

# Coordinate-based weight types that map directly to a coords.type value.
# Any EDGE_WEIGHT_TYPE not in this set is treated as EXPLICIT.
_COORD_TYPES = {"EUC_2D", "CEIL_2D", "ATT", "GEO"}


def _parse_header_and_sections(
    lines: list[str],
) -> tuple[dict[str, str], dict[str, list[str]]]:
    """
    Single-pass split of a TSPLIB file into:
      - header  : dict of KEY -> value string
      - sections: dict of SECTION_KEYWORD -> list of data lines
    """
    header: dict[str, str] = {}
    sections: dict[str, list[str]] = {}
    current_section: str | None = None
    current_lines: list[str] = []

    for raw in lines:
        stripped = raw.strip()
        if not stripped:
            continue
        if stripped == "EOF":
            if current_section:
                sections[current_section] = current_lines[:]
            break

        if stripped in _SECTION_KEYWORDS:
            if current_section:
                sections[current_section] = current_lines[:]
            current_section = stripped
            current_lines = []
            continue

        if current_section is None:
            m = re.match(r"^([A-Z_]+)\s*:\s*(.*)", stripped)
            if m:
                header[m.group(1)] = m.group(2).strip()
        else:
            current_lines.append(stripped)

    # Flush if EOF marker was absent
    if current_section and current_section not in sections:
        sections[current_section] = current_lines

    return header, sections


def _parse_coord_points(section_lines: list[str]) -> list[list[float]]:
    """Parse 'id x y' lines into [[x, y], ...] (node id is discarded)."""
    points: list[list[float]] = []
    for line in section_lines:
        parts = line.split()
        if len(parts) < 3:
            continue
        points.append([float(parts[1]), float(parts[2])])
    return points


def _parse_explicit_matrix(
    section_lines: list[str], dimension: int, ewf: str
) -> np.ndarray:
    """
    Reconstruct a full N×N integer matrix from the EDGE_WEIGHT_SECTION tokens.
    Supported formats: FULL_MATRIX, LOWER_DIAG_ROW, LOWER_ROW,
                       UPPER_DIAG_ROW, UPPER_ROW.
    """
    raw: list[float] = []
    for line in section_lines:
        for tok in line.split():
            raw.append(float(tok))

    n = dimension
    nums = np.array(raw, dtype=np.float64)
    mat = np.zeros((n, n), dtype=np.float64)

    if ewf == "FULL_MATRIX":
        mat = nums.reshape(n, n)

    elif ewf == "LOWER_DIAG_ROW":
        idx = 0
        for r in range(n):
            for c in range(r + 1):
                mat[r, c] = nums[idx]
                mat[c, r] = nums[idx]
                idx += 1

    elif ewf == "LOWER_ROW":
        idx = 0
        for r in range(1, n):
            for c in range(r):
                mat[r, c] = nums[idx]
                mat[c, r] = nums[idx]
                idx += 1

    elif ewf == "UPPER_DIAG_ROW":
        idx = 0
        for r in range(n):
            for c in range(r, n):
                mat[r, c] = nums[idx]
                mat[c, r] = nums[idx]
                idx += 1

    elif ewf == "UPPER_ROW":
        idx = 0
        for r in range(n):
            for c in range(r + 1, n):
                mat[r, c] = nums[idx]
                mat[c, r] = nums[idx]
                idx += 1

    else:
        raise ValueError(f"Unsupported EDGE_WEIGHT_FORMAT: '{ewf}'")

    np.fill_diagonal(mat, 0)
    return mat.astype(np.int64)


def parse_tsp_file(path: Path) -> tuple[dict, str]:
    """
    Parse a single .tsp file.

    Returns (result, internal_name) where result is a dict with the mandatory
    and any available optional fields (best_known is left as None for the
    caller to fill).
    """
    text = path.read_text(errors="replace")
    header, sections = _parse_header_and_sections(text.splitlines())

    internal_name = header.get("NAME", path.stem)
    comment = header.get("COMMENT", "")
    dimension = int(header.get("DIMENSION", 0))
    ewt = header.get("EDGE_WEIGHT_TYPE", "").upper()
    ewf = header.get("EDGE_WEIGHT_FORMAT", "").upper()

    # --- Coordinates ---------------------------------------------------------
    # Prefer NODE_COORD_SECTION; fall back to DISPLAY_DATA_SECTION.
    # The coord type is taken directly from EDGE_WEIGHT_TYPE for standard
    # coordinate-based instances.  DISPLAY_DATA_SECTION is only present in
    # EXPLICIT files that additionally supply a 2-D layout for visualisation;
    # in that case we label the type "EUC_2D" as the coordinates are always
    # plain 2-D Cartesian in that context.
    coords: dict | None = None

    if "NODE_COORD_SECTION" in sections:
        coord_type = ewt if ewt in _COORD_TYPES else "EUC_2D"
        points = _parse_coord_points(sections["NODE_COORD_SECTION"])
        if points:
            coords = {"type": coord_type, "points": points}

    elif "DISPLAY_DATA_SECTION" in sections:
        points = _parse_coord_points(sections["DISPLAY_DATA_SECTION"])
        if points:
            coords = {"type": "EUC_2D", "points": points}

    # --- Explicit distance matrix --------------------------------------------
    # Only emitted when the file itself provides the weights (EXPLICIT).
    matrix: np.ndarray | None = None
    if ewt == "EXPLICIT" and "EDGE_WEIGHT_SECTION" in sections:
        matrix = _parse_explicit_matrix(sections["EDGE_WEIGHT_SECTION"], dimension, ewf)

    # --- Assemble result -----------------------------------------------------
    result: dict = {
        "name": path.stem,
        "best_known": None,  # filled by caller
    }

    if comment:
        result["comment"] = comment
    if internal_name != path.stem:
        result["internal_name"] = internal_name
    if coords is not None:
        result["coords"] = coords
    if matrix is not None:
        result["distance_matrix"] = matrix  # np.ndarray, serialised by _to_json

    return result, internal_name


# ---------------------------------------------------------------------------
# JSON serialisation
# ---------------------------------------------------------------------------


def _to_json(data: dict) -> str:
    """
    Serialise the result dict to a JSON string.

    All fields are pretty-printed (indent=2) except distance_matrix, whose
    rows are written as compact single-line arrays.  This keeps the file
    human-readable while avoiding the O(N²) newline/indent overhead that
    json.dumps would otherwise produce for large matrices.
    """
    matrix: np.ndarray | None = data.pop("distance_matrix", None)

    body = json.dumps(data, indent=2, ensure_ascii=False)

    if matrix is None:
        return body

    row_strings = ["    [" + ",".join(map(str, row.tolist())) + "]" for row in matrix]
    matrix_json = "[\n" + ",\n".join(row_strings) + "\n  ]"

    # Inject just before the closing brace
    injected = body[:-1].rstrip() + ',\n  "distance_matrix": ' + matrix_json + "\n}"

    # Restore so the caller can still inspect the dict if needed
    data["distance_matrix"] = matrix
    return injected


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def main() -> None:
    script_dir = Path(__file__).parent
    tsplib_dir = script_dir / "tsplib"
    sol_path = tsplib_dir / "solutions"

    if not tsplib_dir.is_dir():
        print(f"ERROR: tsplib directory not found: {tsplib_dir}", file=sys.stderr)
        sys.exit(1)

    solutions = load_solutions(sol_path)
    print(f"Loaded {len(solutions)} best-known solutions.")

    tsp_files = sorted(tsplib_dir.glob("*.tsp"))
    print(f"Found {len(tsp_files)} .tsp files to convert.\n")

    ok = failed = 0
    for tsp_path in tsp_files:
        out_path = tsp_path.with_suffix(".json")
        print(f"  {tsp_path.name}  ->  {out_path.name}", end="  ", flush=True)
        try:
            data, internal_name = parse_tsp_file(tsp_path)

            # Prefer the file stem so that e.g. linhp318.tsp (NAME: lin318)
            # picks up its own best-known value rather than lin318's.
            stem = tsp_path.stem
            best = (
                solutions.get(stem)
                or solutions.get(stem.lower())
                or solutions.get(internal_name)
                or solutions.get(internal_name.lower())
            )
            data["best_known"] = best

            out_path.write_text(_to_json(data), encoding="utf-8")

            coords = data.get("coords")
            coord_type = coords["type"] if coords else "—"
            has_matrix = "distance_matrix" in data
            bk = data["best_known"]
            print(
                f"[bk={bk}, "
                f"coords={coord_type}, "
                f"matrix={'yes' if has_matrix else 'no'}]"
            )
            ok += 1

        except Exception as exc:
            import traceback

            print(f"ERROR: {exc}", file=sys.stderr)
            traceback.print_exc(file=sys.stderr)
            failed += 1

    print(f"\nDone.  {ok} converted, {failed} failed.")


if __name__ == "__main__":
    main()

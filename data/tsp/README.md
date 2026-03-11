# TSP Instances

This directory contains Travelling Salesman Problem (TSP) instances sourced from the [TSPLIB](http://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/) benchmark library, converted to JSON for easier consumption.

The conversion script is [`tsplib_to_json.py`](tsplib_to_json.py).  
All JSON files live in the [`tsplib/`](tsplib/) subdirectory alongside their
original `.tsp` sources.


## JSON Format

Every instance file is a JSON object with two mandatory fields and up to three
optional fields.

### Mandatory fields

| Field        | Type    | Description                                          |
|--------------|---------|------------------------------------------------------|
| `name`       | string  | Unique identifier for the instance (the file stem).  |
| `best_known` | integer | Length of the shortest tour known for this instance. |

### Optional fields

| Field             | Type                  | Description |
|-------------------|-----------------------|-------------|
| `comment`         | string                | Human-readable description copied from the original `.tsp` header. |
| `internal_name`   | string                | Original `NAME` field from the `.tsp` header, present only when it differs from `name`. |
| `coords`          | object                | Node coordinates (see [Coordinates](#coordinates) below). |
| `distance_matrix` | `[[int, ...], ...]`   | Full symmetric N×N integer distance matrix. Present only for `EXPLICIT` instances, i.e. when the distances are given directly in the source file rather than derived from coordinates. Serialised with one row per line. |

At least one of `coords` or `distance_matrix` is always present. A handful of
instances carry both: the matrix was given explicitly in the source file and
display coordinates were also provided (coordinates are for visualisation only
in that case; the matrix is authoritative).


## Coordinates

When present, `coords` is an object with two fields:

| Field    | Type              | Description |
|----------|-------------------|-------------|
| `type`   | string            | Coordinate system / distance formula to use (see table below). |
| `points` | `[[x, y], ...]`   | One `[x, y]` vector per city, in city order (0-indexed). |

`dimension` is deliberately omitted from the JSON: it is trivially inferred
from `len(coords.points)` or `len(distance_matrix)`.

### Coordinate types

| Type     | Coordinate meaning          | Distance formula |
|----------|-----------------------------|------------------|
| `EUC_2D` | Cartesian plane             | `round(sqrt((x1-x2)² + (y1-y2)²))` |
| `CEIL_2D`| Cartesian plane             | `ceil(sqrt((x1-x2)² + (y1-y2)²))` |
| `ATT`    | Cartesian plane (scaled)    | Pseudo-Euclidean: `rij = sqrt(((x1-x2)² + (y1-y2)²) / 10)`, `tij = round(rij)`, result is `tij + 1` if `tij < rij` else `tij`. |
| `GEO`    | Geographical (lat/lon)      | Great-circle distance on a sphere of radius 6378.388 km. Coordinates are encoded as `DD.MM` (integer degrees + decimal minutes), **not** decimal degrees. |

> **Note on `GEO` coordinates.** The value `38.24` means 38 degrees and
> 24 minutes (≈ 38.4°), not 38.24 decimal degrees. The conversion to radians
> is: `π × (deg + 5/3 × minutes) / 180`, where `deg = floor(v)` and
> `minutes = v − deg`.


## Instance breakdown

| Condition                              | Count |
|----------------------------------------|------:|
| `coords` only (`EUC_2D`)               |    73 |
| `coords` only (`GEO`)                  |    10 |
| `coords` only (`CEIL_2D`)              |     4 |
| `coords` only (`ATT`)                  |     2 |
| `distance_matrix` only                 |    12 |
| `coords` (`EUC_2D`) **+** `distance_matrix` |  5 |
| **Total**                              |   111 |


## Examples

### Coordinates only — `berlin52.json` (`EUC_2D`)

```berlin52.json
{
  "name": "berlin52",
  "best_known": 7542,
  "comment": "52 locations in Berlin (Groetschel)",
  "coords": {
    "type": "EUC_2D",
    "points": [
      [565.0, 575.0],
      [25.0, 185.0],
      ...
    ]
  }
}
```

### Geographical coordinates — `ulysses16.json` (`GEO`)

```ulysses16.json
{
  "name": "ulysses16",
  "best_known": 6859,
  "comment": "Odyssey of Ulysses (Groetschel/Padberg)",
  "coords": {
    "type": "GEO",
    "points": [
      [38.24, 20.42],
      [39.57, 26.15],
      ...
    ]
  }
}
```

### Distance matrix only — `fri26.json`

```fri26.json
{
  "name": "fri26",
  "best_known": 937,
  "comment": "26 Staedte (Fricker)",
  "distance_matrix": [
    [0,83,93,129,...],
    [83,0,40,53,...],
    ...
  ]
}
```

### Both coordinates and matrix — `bayg29.json`

```bayg29.json
{
  "name": "bayg29",
  "best_known": 1610,
  "comment": "29 Cities in Bavaria, geographical distances (Groetschel,Juenger,Reinelt)",
  "coords": {
    "type": "EUC_2D",
    "points": [
      [1150.0, 1760.0],
      [630.0, 1660.0],
      ...
    ]
  },
  "distance_matrix": [
    [0,97,205,139,...],
    [97,0,129,103,...],
    ...
  ]
}
```


## Source

All instances are taken from the TSPLIB95 benchmark set maintained by
Gerhard Reinelt at Heidelberg University. The `solutions` file in
[`tsplib/`](tsplib/) lists the best-known tour length for each instance.

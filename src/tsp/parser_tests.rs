use super::*;

const GR17_JSON: &str = r#"{
    "name": "gr17",
    "best_known": 2085,
    "comment": "17-city problem",
    "distance_matrix": [
        [0,633,257,91,412,150,80,134,259,505,353,324,70,211,268,246,121],
        [633,0,390,661,227,488,572,530,555,289,282,638,567,466,420,745,518],
        [257,390,0,228,169,112,196,154,372,262,110,437,191,74,53,472,142],
        [91,661,228,0,383,120,77,105,175,476,324,240,27,182,239,237,84],
        [412,227,169,383,0,267,351,309,338,196,61,421,346,243,199,528,297],
        [150,488,112,120,267,0,63,34,264,360,208,329,83,105,123,364,35],
        [80,572,196,77,351,63,0,29,232,444,292,297,47,150,207,332,29],
        [134,530,154,105,309,34,29,0,249,402,250,314,68,108,165,349,36],
        [259,555,372,175,338,264,232,249,0,495,352,95,189,326,383,202,236],
        [505,289,262,476,196,360,444,402,495,0,154,578,439,336,240,685,390],
        [353,282,110,324,61,208,292,250,352,154,0,435,287,184,140,542,238],
        [324,638,437,240,421,329,297,314,95,578,435,0,254,391,448,157,301],
        [70,567,191,27,346,83,47,68,189,439,287,254,0,145,202,289,55],
        [211,466,74,182,243,105,150,108,326,336,184,391,145,0,57,426,96],
        [268,420,53,239,199,123,207,165,383,240,140,448,202,57,0,483,153],
        [246,745,472,237,528,364,332,349,202,685,542,157,289,426,483,0,336],
        [121,518,142,84,297,35,29,36,236,390,238,301,55,96,153,336,0]
    ]
}"#;

const BERLIN52_JSON: &str = r#"{
    "name": "berlin52",
    "best_known": 7542,
    "comment": "52 locations in Berlin",
    "coords": {
        "type": "EUC_2D",
        "points": [
            [565.0, 575.0], [25.0, 185.0], [345.0, 750.0],
            [945.0, 685.0], [845.0, 655.0], [880.0, 660.0],
            [25.0, 230.0], [525.0, 1000.0], [580.0, 1175.0],
            [650.0, 1130.0], [1605.0, 620.0], [1220.0, 580.0],
            [1465.0, 200.0], [1530.0, 5.0], [845.0, 680.0],
            [725.0, 370.0], [145.0, 665.0], [415.0, 635.0],
            [510.0, 875.0], [560.0, 365.0], [300.0, 465.0],
            [520.0, 585.0], [480.0, 415.0], [835.0, 625.0],
            [975.0, 580.0], [1215.0, 245.0], [1320.0, 315.0],
            [1250.0, 400.0], [660.0, 180.0], [410.0, 250.0],
            [420.0, 555.0], [575.0, 665.0], [1150.0, 1160.0],
            [700.0, 580.0], [685.0, 595.0], [685.0, 610.0],
            [770.0, 610.0], [795.0, 645.0], [720.0, 635.0],
            [760.0, 650.0], [475.0, 960.0], [95.0, 260.0],
            [875.0, 920.0], [700.0, 500.0], [555.0, 815.0],
            [830.0, 485.0], [1170.0, 65.0], [830.0, 610.0],
            [605.0, 625.0], [595.0, 360.0], [1340.0, 725.0],
            [1740.0, 245.0]
        ]
    }
}"#;

#[test]
fn parse_matrix_only_instance() {
    let inst = TspInstance::from_json_str(GR17_JSON).unwrap();
    assert_eq!(inst.name, "gr17");
    assert_eq!(inst.n, 17);
    assert_eq!(inst.best_known, 2085);
    assert!(inst.coords().is_none());
    assert!(inst.coord_type().is_none());
    assert!(matches!(inst.distance_source, DistanceSource::Matrix(_)));
    // Diagonal must be zero.
    for i in 0..17 {
        assert_eq!(inst.distance(i, i), 0.0);
    }
    // Spot-check a known value.
    assert_eq!(inst.distance(0, 1), 633.0);
    assert_eq!(inst.distance(1, 0), 633.0);
}

#[test]
fn parse_coords_euc2d_instance() {
    let inst = TspInstance::from_json_str(BERLIN52_JSON).unwrap();
    assert_eq!(inst.name, "berlin52");
    assert_eq!(inst.n, 52);
    assert!(inst.coords().is_some());
    assert!(matches!(inst.coord_type(), Some(CoordType::Euc2D)));
    assert!(matches!(
        inst.distance_source,
        DistanceSource::Coords { .. }
    ));
    // Diagonal must be zero.
    for i in 0..52 {
        assert_eq!(inst.distance(i, i), 0.0);
    }
    // Distances must be symmetric for EUC_2D.
    for i in 0..52 {
        for j in 0..52 {
            assert_eq!(inst.distance(i, j), inst.distance(j, i));
        }
    }
}

#[test]
fn coords_instance_does_not_store_matrix() {
    // The whole point of the refactor: no matrix is materialised.
    let inst = TspInstance::from_json_str(BERLIN52_JSON).unwrap();
    assert!(
        matches!(inst.distance_source, DistanceSource::Coords { .. }),
        "coords-based instance must not store a pre-computed matrix"
    );
}

#[test]
fn matrix_instance_does_not_store_coords() {
    // Matrix-only instances have no coords.
    let inst = TspInstance::from_json_str(GR17_JSON).unwrap();
    assert!(
        matches!(inst.distance_source, DistanceSource::Matrix(_)),
        "matrix-based instance must not store coords"
    );
}

#[test]
fn both_given_matrix_wins() {
    // When both coords and distance_matrix are present, the matrix is used
    // and coords are discarded.
    let json = r#"{
        "name": "both",
        "best_known": 10,
        "coords": {
            "type": "EUC_2D",
            "points": [[0.0,0.0],[3.0,4.0]]
        },
        "distance_matrix": [
            [0, 99],
            [99, 0]
        ]
    }"#;
    let inst = TspInstance::from_json_str(json).unwrap();
    // The matrix value (99) must win over the EUC_2D value (5).
    assert_eq!(inst.distance(0, 1), 99.0);
    assert!(matches!(inst.distance_source, DistanceSource::Matrix(_)));
}

#[test]
fn edges_count() {
    let inst = TspInstance::from_json_str(GR17_JSON).unwrap();
    let edge_count = inst.edges().count();
    // n*(n-1) directed edges.
    assert_eq!(edge_count, 17 * 16);
}

#[test]
fn matrix_not_square_error() {
    let bad = r#"{
        "name": "bad",
        "best_known": 0,
        "distance_matrix": [[0,1],[2,3,4]]
    }"#;
    assert!(matches!(
        TspInstance::from_json_str(bad),
        Err(ParseError::Inconsistent(_))
    ));
}

#[test]
fn neither_coords_nor_matrix_error() {
    let bad = r#"{"name":"bad","best_known":0}"#;
    assert!(matches!(
        TspInstance::from_json_str(bad),
        Err(ParseError::Inconsistent(_))
    ));
}

#[test]
fn empty_coords_points_error() {
    let bad = r#"{
        "name": "bad",
        "best_known": 0,
        "coords": { "type": "EUC_2D", "points": [] }
    }"#;
    assert!(matches!(
        TspInstance::from_json_str(bad),
        Err(ParseError::Inconsistent(_))
    ));
}

#![cfg(feature = "selection-storage")]
#[path = "support/selection_leaf.rs"]
mod support;

use opencaddocument::selection::{DocumentSelection, SelectionPayload};
use opencaddocument::selection_storage::{decode, encode};

#[test]
fn v4_roundtrips_all_eight_families_after_source_drop() {
    let (source, request) = support::source_with_leaves(support::leaf_cases());
    let selection = DocumentSelection::capture(&source, &request)
        .unwrap()
        .selection;
    drop(source);
    let bytes = encode(&selection).expect("generic V4 storage");
    assert_eq!(&bytes[8..10], &[0, 4]);
    let restored = decode(&bytes).unwrap();
    assert_eq!(restored, selection);
    assert_eq!(
        restored
            .records()
            .iter()
            .filter(|r| matches!(r.payload, SelectionPayload::Entity(_)))
            .count(),
        8
    );
}

#[test]
fn float_bits_survive_generic_storage() {
    use opencaddocument::{entities::Point, EntityType, Vector3};
    let values = [
        -0.0,
        f64::from_bits(0x7ff8_0000_0000_0042),
        f64::from_bits(0xfff8_0000_0000_0099),
    ];
    let mut point = Point::new();
    point.location = Vector3::new(values[0], values[1], values[2]);
    let (source, request) = support::source_with_leaves(vec![("POINT", EntityType::Point(point))]);
    let selection = DocumentSelection::capture(&source, &request)
        .unwrap()
        .selection;
    let restored = decode(&encode(&selection).unwrap()).unwrap();
    let point = restored
        .records()
        .iter()
        .find_map(|r| match &r.payload {
            SelectionPayload::Entity(e) => match e.as_ref() {
                EntityType::Point(v) => Some(v),
                _ => None,
            },
            _ => None,
        })
        .unwrap();
    assert_eq!(
        [
            point.location.x.to_bits(),
            point.location.y.to_bits(),
            point.location.z.to_bits()
        ],
        values.map(f64::to_bits)
    );
}

#[test]
fn legacy_owner_version_stays_unchanged() {
    use opencaddocument::{entities::Line, EntityType, Vector3};
    let (source, request) = support::source_with_leaves(vec![(
        "LINE",
        EntityType::Line(Line::from_points(Vector3::ZERO, Vector3::UNIT_X)),
    )]);
    let selection = DocumentSelection::capture(&source, &request)
        .unwrap()
        .selection;
    let bytes = encode(&selection).unwrap();
    assert_eq!(&bytes[8..10], &[0, 1]);
    assert_eq!(decode(&bytes).unwrap(), selection);
}

fn one(name: &str) -> Vec<u8> {
    let cases = support::leaf_cases()
        .into_iter()
        .filter(|(n, _)| *n == name)
        .collect();
    let (source, request) = support::source_with_leaves(cases);
    encode(
        &DocumentSelection::capture(&source, &request)
            .unwrap()
            .selection,
    )
    .unwrap()
}
fn framed(body: &[u8], version: u8) -> Vec<u8> {
    let mut b = b"OCADSEL\0".to_vec();
    b.extend_from_slice(&[0, version, 1]);
    b.extend_from_slice(&(body.len() as u32).to_be_bytes());
    b.extend_from_slice(body);
    b
}
fn changed(name: &str, f: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let bytes = one(name);
    let mut v: serde_json::Value = rmp_serde::from_slice(&bytes[15..]).unwrap();
    f(&mut v);
    framed(&rmp_serde::to_vec_named(&v).unwrap(), 4)
}
#[test]
fn v4_checks_actual_model_schema() {
    let b = changed("RAY", |v| v["model_schema"] = "future".into());
    assert_eq!(
        decode(&b).unwrap_err().kind,
        opencaddocument::selection_storage::SelectionStorageErrorKind::UnsupportedVersion
    );
}
#[test]
fn rejects_ignored_model_and_skipped_raw_fields() {
    for key in ["future_geometry", "raw_record"] {
        let b = changed("RAY", |v| {
            v["records"][0]["payload"][1]["Ray"]["common"][key] = serde_json::json!({"x":1})
        });
        let e = decode(&b).unwrap_err();
        assert!(e.message.contains("ignored"), "{e}");
        assert!(e.path.unwrap().contains(key));
    }
    let b = changed("LWPOLYLINE", |v| {
        v["records"][0]["payload"][1]["LwPolyline"]["vertices"][0]["new_field"] = 3.into()
    });
    assert!(decode(&b).unwrap_err().message.contains("ignored"));
}
#[test]
fn point_context_roundtrips_and_is_required() {
    let cases = support::leaf_cases()
        .into_iter()
        .filter(|(n, _)| *n == "POINT")
        .collect();
    let (mut source, request) = support::source_with_leaves(cases);
    source.header.point_display_mode = 3;
    source.header.point_display_size = -5.0;
    let s = DocumentSelection::capture(&source, &request)
        .unwrap()
        .selection;
    assert_eq!(
        decode(&encode(&s).unwrap())
            .unwrap()
            .context()
            .point_display,
        s.context().point_display
    );
    for remove in [false, true] {
        let b = changed("POINT", |v| {
            if remove {
                v["context"]
                    .as_object_mut()
                    .unwrap()
                    .remove("point_display");
            } else {
                v["context"]["point_display"] = serde_json::Value::Null;
            }
        });
        assert!(decode(&b).is_err());
    }
}
#[test]
fn rejects_inconsistent_root_ledger_and_attachments() {
    for b in [
        changed("RAY", |v| v["requirements"].as_array_mut().unwrap().clear()),
        changed("RAY", |v| {
            v["records"][0]["payload"][1]["Ray"]["common"]["reactors"] = serde_json::json!([900])
        }),
        changed("RAY", |v| v["roots"][0]["handle"] = 999.into()),
    ] {
        assert!(decode(&b).is_err());
    }
}
#[test]
fn rejects_float32_binary_extensions_and_legacy_float64() {
    for body in [vec![0xca, 0, 0, 0, 0], vec![0xc4, 0], vec![0xd4, 0, 0]] {
        assert!(decode(&framed(&body, 4)).is_err());
    }
    let b = one("RAY");
    for version in [1, 2, 3] {
        assert!(decode(&framed(&b[15..], version)).is_err());
    }
}
#[test]
fn mixed_legacy_and_entity_uses_v4() {
    use opencaddocument::{entities::Line, EntityType, Vector3};
    let mut cases = support::leaf_cases();
    cases.push((
        "LINE",
        EntityType::Line(Line::from_points(Vector3::ZERO, Vector3::UNIT_X)),
    ));
    let (source, request) = support::source_with_leaves(cases);
    let s = DocumentSelection::capture(&source, &request)
        .unwrap()
        .selection;
    let b = encode(&s).unwrap();
    assert_eq!(b[9], 4);
    assert_eq!(decode(&b).unwrap(), s);
}

#[test]
fn reads_independently_authored_v4_fixtures() {
    for bytes in [
        include_bytes!("fixtures/selection/v4/ray.msgpack").as_slice(),
        include_bytes!("fixtures/selection/v4/circle.msgpack").as_slice(),
    ] {
        let s = decode(bytes).unwrap();
        assert_eq!(s.roots().len(), 1);
        assert_eq!(decode(&encode(&s).unwrap()).unwrap(), s);
        match &s.records()[0].payload {
            SelectionPayload::Entity(e) => match e.as_ref() {
                opencaddocument::EntityType::Ray(v) => {
                    assert_eq!(v.base_point, opencaddocument::Vector3::new(2.0, 3.0, 4.0));
                    assert_eq!(v.direction, opencaddocument::Vector3::UNIT_X);
                }
                opencaddocument::EntityType::Circle(v) => {
                    assert_eq!(v.radius, 2.5);
                    assert_eq!(v.thickness.to_bits(), (-0.0f64).to_bits());
                }
                _ => panic!(),
            },
            _ => panic!(),
        }
    }
}
#[test]
fn rejects_duplicate_model_fields_and_unknown_variants() {
    let bytes = one("RAY");
    let body = &bytes[15..];
    let at = body.windows(4).position(|w| w == b"\xa3Ray").unwrap();
    let map_at = at + 4;
    assert_eq!(body[map_at], 0x83);
    let mut model: serde_json::Value = rmp_serde::from_slice(body).unwrap();
    let entity = model["records"][0]["payload"][1]["Ray"].clone();
    for alias in ["FutureRay", "Line", "MLine"] {
        model["records"][0]["payload"][1] = serde_json::json!({alias:entity});
        assert!(decode(&framed(&rmp_serde::to_vec_named(&model).unwrap(), 4)).is_err());
    }
    // Duplicate a top-level model field by inserting its encoded bytes at map start.
    let mut duplicate = body.to_vec();
    duplicate[map_at] = 0x84;
    let field = [
        vec![0xaa],
        b"base_point".to_vec(),
        rmp_serde::to_vec_named(&serde_json::json!({"x":1.0,"y":2.0,"z":3.0})).unwrap(),
    ]
    .concat();
    duplicate.splice(map_at + 1..map_at + 1, field);
    assert!(decode(&framed(&duplicate, 4))
        .unwrap_err()
        .message
        .contains("duplicate field"));
}
#[test]
fn v4_preflight_applies_global_limits() {
    use opencaddocument::selection_storage::SelectionStorageErrorKind as K;
    for (marker, limit) in [(0xdd, 262_144u32), (0xdf, 262_144), (0xdb, 1_048_576)] {
        let mut body = vec![marker];
        body.extend_from_slice(&(limit + 1).to_be_bytes());
        assert_eq!(
            decode(&framed(&body, 4)).unwrap_err().kind,
            K::LimitExceeded
        );
    }
    let mut body = vec![0x91; 17];
    body.push(0xc0);
    assert_eq!(
        decode(&framed(&body, 4)).unwrap_err().kind,
        K::LimitExceeded
    );
    // Two legal large containers together exceed the one shared value budget.
    let mut body = vec![0x94];
    for _ in 0..4 {
        body.push(0xdd);
        body.extend_from_slice(&262_144u32.to_be_bytes());
        body.resize(body.len() + 262_144, 0xc0);
    }
    assert_eq!(
        decode(&framed(&body, 4)).unwrap_err().kind,
        K::LimitExceeded
    );
}

#[test]
fn spline_nondefault_fields_and_both_definitions_are_retained() {
    let (_, mut e) = support::leaf_cases().remove(5);
    let opencaddocument::EntityType::Spline(v) = &mut e else {
        panic!()
    };
    v.fit_points = vec![
        opencaddocument::Vector3::ZERO,
        opencaddocument::Vector3::UNIT_Y,
    ];
    v.weights = vec![1.0, 2.0];
    v.flags.rational = true;
    v.flags.planar = true;
    v.flags.closed = true;
    v.knot_tolerance = 1e-7;
    v.control_tolerance = 2e-7;
    v.fit_tolerance = 3e-7;
    v.begin_tangent = opencaddocument::Vector3::UNIT_X;
    v.end_tangent = opencaddocument::Vector3::UNIT_Y;
    v.knot_parameterization = 15;
    v.cv_frame_visible = true;
    v.dwg_flags1 = 1024;
    v.dwg_scenario = Some(1);
    v.dxf_flags = 2048;
    let (source, req) = support::source_with_leaves(vec![("SPLINE", e)]);
    let s = DocumentSelection::capture(&source, &req).unwrap().selection;
    drop(source);
    assert_eq!(decode(&encode(&s).unwrap()).unwrap(), s);
}

#[test]
fn ignored_field_paths_resolve_in_the_actual_wire_body() {
    for bytes in [
        changed("RAY", |v| {
            v["records"][0]["payload"][1]["Ray"]["future~/field"] = 42.into()
        }),
        changed("RAY", |v| {
            v["records"][0]["payload"][1]["Ray"]["common"]["future"] = 42.into()
        }),
        changed("LWPOLYLINE", |v| {
            v["records"][0]["payload"][1]["LwPolyline"]["vertices"][0]["future"] = 42.into()
        }),
        changed("RAY", |v| {
            v["records"][0]["payload"][1]["Ray"]["common"]["color"] =
                serde_json::json!({"Rgb":{"r":1,"g":2,"b":3,"future":42}})
        }),
    ] {
        let body: serde_json::Value = rmp_serde::from_slice(&bytes[15..]).unwrap();
        let e = decode(&bytes).unwrap_err();
        let path = e.path.expect("model field location");
        assert_eq!(
            body.pointer(&path),
            Some(&serde_json::json!(42)),
            "{path}: {}",
            e.message
        );
    }
}

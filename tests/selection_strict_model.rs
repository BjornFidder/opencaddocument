#![cfg(feature = "selection-storage")]
use opencaddocument::selection_storage::decode;
fn bytes(mutator: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let fixture = include_bytes!("fixtures/selection/v4/ray.msgpack");
    let mut body: serde_json::Value = rmp_serde::from_slice(&fixture[15..]).unwrap();
    mutator(&mut body);
    let payload = rmp_serde::to_vec_named(&body).unwrap();
    let mut result = fixture[..11].to_vec();
    result.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    result.extend(payload);
    result
}
#[test]
fn reject_positional_ray_struct() {
    let b = bytes(|v| {
        let ray = &v["records"][0]["payload"][1]["Ray"];
        let seq = serde_json::json!([ray["common"], ray["base_point"], ray["direction"]]);
        v["records"][0]["payload"][1]["Ray"] = seq;
    });
    assert!(decode(&b).is_err(), "V4 accepted positional Ray struct");
}
#[test]
fn reject_positional_vector_struct() {
    let b = bytes(|v| {
        v["records"][0]["payload"][1]["Ray"]["base_point"] = serde_json::json!([2.0, 3.0, 4.0])
    });
    assert!(decode(&b).is_err(), "V4 accepted positional Vector3 struct");
}
#[test]
fn reject_lossy_integer_for_float_geometry() {
    let b = bytes(|v| {
        v["records"][0]["payload"][1]["Ray"]["base_point"]["x"] =
            serde_json::json!(9_007_199_254_740_993u64)
    });
    assert!(
        decode(&b).is_err(),
        "integer geometry must not coerce to f64"
    );
}
#[test]
fn reject_integer_point_display_size() {
    let mut p = opencaddocument::entities::Point::new();
    p.location = opencaddocument::Vector3::UNIT_X;
    let mut source = opencaddocument::Document::new();
    let h = source
        .add_entity(opencaddocument::EntityType::Point(p))
        .unwrap();
    let mut req = opencaddocument::selection::CaptureRequest::new("point", vec![h]);
    req.external
        .insert(opencaddocument::selection::SelectionRecordKey {
            kind: opencaddocument::selection::SelectionRecordKind::Layer,
            handle: source.layers.get("0").unwrap().handle,
        });
    let s = opencaddocument::selection::DocumentSelection::capture(&source, &req)
        .unwrap()
        .selection;
    let b = opencaddocument::selection_storage::encode(&s).unwrap();
    let mut v: serde_json::Value = rmp_serde::from_slice(&b[15..]).unwrap();
    v["context"]["point_display"]["size"] = serde_json::json!(1);
    let payload = rmp_serde::to_vec_named(&v).unwrap();
    let mut b = b[..11].to_vec();
    b.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    b.extend(payload);
    assert!(
        decode(&b).is_err(),
        "Point display must require float64 too"
    );
}

#[test]
fn rgb_variant_requires_a_named_map() {
    let valid = bytes(|v| {
        v["records"][0]["payload"][1]["Ray"]["common"]["color"] =
            serde_json::json!({"Rgb":{"r":1,"g":2,"b":3}})
    });
    assert!(decode(&valid).is_ok());
    let invalid = bytes(|v| {
        v["records"][0]["payload"][1]["Ray"]["common"]["color"] = serde_json::json!({"Rgb":[1,2,3]})
    });
    assert!(decode(&invalid).is_err());
}
#[test]
fn exact_integer_geometry_still_requires_float64() {
    let invalid =
        bytes(|v| v["records"][0]["payload"][1]["Ray"]["base_point"]["x"] = serde_json::json!(1));
    assert!(decode(&invalid).is_err());
}

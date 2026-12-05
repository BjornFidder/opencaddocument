//! Physical codec characterization before introducing native instance clips.
use opencaddocument::objects::{
    Dictionary, ObjectType, SpatialFilter, XRecord, XRecordEntry, XRecordValue,
};
use opencaddocument::types::{Matrix4, Vector2, Vector3};
use opencaddocument::{Document, DwgReader, DwgWriter, DxfReader, DxfWriter};
use std::io::Cursor;

fn physical(source: &Document, dwg: bool) -> Document {
    let bytes = if dwg {
        DwgWriter::write_to_vec(source).unwrap()
    } else {
        DxfWriter::new(source).write_to_vec().unwrap()
    };
    let outcome = if dwg {
        DwgReader::from_stream(Cursor::new(bytes))
            .read_with_stats()
            .unwrap()
    } else {
        DxfReader::from_reader(Cursor::new(bytes))
            .unwrap()
            .read_with_stats()
            .unwrap()
    };
    assert!(outcome.stats.stream_completed);
    assert_eq!(outcome.stats.recovered_errors, 0);
    assert_eq!(outcome.stats.skipped_source_records, 0);
    outcome.document
}

fn roundtrip(filter: SpatialFilter) -> Vec<SpatialFilter> {
    let mut document = Document::new();
    let root = document.header.named_objects_dict_handle;
    let owner = document.allocate_handle();
    let handle = document.allocate_handle();
    let mut dictionary = Dictionary::new();
    dictionary.handle = owner;
    dictionary.owner = root;
    dictionary.entries.push(("SPATIAL".into(), handle));
    document
        .objects
        .insert(owner, ObjectType::Dictionary(dictionary));
    if let Some(ObjectType::Dictionary(root)) = document.objects.get_mut(&root) {
        root.entries.push(("XCLIP_BASELINE".into(), owner));
    } else {
        panic!("expected root dictionary");
    }
    let mut filter = filter;
    filter.handle = handle;
    filter.owner = owner;
    document
        .objects
        .insert(handle, ObjectType::SpatialFilter(Box::new(filter)));
    [false, true]
        .into_iter()
        .map(|dwg| {
            let read = physical(&document, dwg);
            let filters: Vec<_> = read
                .objects
                .values()
                .filter_map(|object| match object {
                    ObjectType::SpatialFilter(filter) => Some((**filter).clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(filters.len(), 1, "dwg={dwg}");
            filters.into_iter().next().unwrap()
        })
        .collect()
}

#[test]
fn rectangle_inverse_instance_witness() {
    let mut filter = SpatialFilter::new();
    filter.boundary_points = vec![Vector2::new(210., 160.), Vector2::new(240., 190.)];
    filter.inverse_block_transform = Matrix4 {
        m: [
            [1., 0., 0., -200.],
            [0., 1., 0., -150.],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ],
    };
    for read in roundtrip(filter.clone()) {
        assert_eq!(read.boundary_points, filter.boundary_points);
        assert_eq!(read.inverse_block_transform, filter.inverse_block_transform);
        let m = read.inverse_block_transform.m;
        let q = [210., 160., 0., 1.];
        let p: Vec<f64> = m[..3]
            .iter()
            .map(|row| row.iter().zip(q).map(|(a, b)| a * b).sum())
            .collect();
        assert_eq!(p, [10., 10., 0.]);
    }
}

#[test]
fn nondefault_plane_and_signed_depths() {
    let mut filter = SpatialFilter::new();
    filter.boundary_points = vec![Vector2::new(-2., -1.), Vector2::new(3., 4.)];
    filter.normal = Vector3::new(0., 1., 0.);
    filter.origin = Vector3::new(11., 13., 17.);
    filter.front_clip = Some(7.);
    filter.back_clip = Some(3.);
    // WCS -> clip ECS: X=(-1,0,0), Y=(0,0,1), normal=(0,1,0).
    // Thus (u,v,w) maps back to (11-u,13+w,17+v).
    filter.clip_bound_transform = Matrix4 {
        m: [
            [-1., 0., 0., 11.],
            [0., 0., 1., -17.],
            [0., 1., 0., -13.],
            [0., 0., 0., 1.],
        ],
    };
    for read in roundtrip(filter.clone()) {
        assert_eq!(read.normal, filter.normal);
        assert_eq!(read.origin, filter.origin);
        assert_eq!(read.front_clip, filter.front_clip);
        assert_eq!(read.back_clip, filter.back_clip);
        assert_eq!(read.clip_bound_transform, filter.clip_bound_transform);
        for (world, expected) in [
            (Vector3::new(9., 13., 20.), Vector3::new(2., 3., 0.)),
            (Vector3::new(9., 20., 20.), Vector3::new(2., 3., 7.)),
            (Vector3::new(9., 10., 20.), Vector3::new(2., 3., -3.)),
        ] {
            assert_eq!(read.clip_bound_transform.transform_point(world), expected);
        }
    }
}

#[test]
fn inverted_roundtrip_sections() {
    let mut document = Document::new();
    let handle = document.allocate_handle();
    let mut filter = SpatialFilter::new();
    filter.handle = handle;
    filter.owner = document.header.named_objects_dict_handle;
    filter.boundary_points = vec![
        Vector2::new(0., 0.),
        Vector2::new(8., 0.),
        Vector2::new(8., 9.),
    ];
    document
        .objects
        .insert(handle, ObjectType::SpatialFilter(Box::new(filter)));
    let root_handle = document.header.named_objects_dict_handle;
    if let Some(ObjectType::Dictionary(root)) = document.objects.get_mut(&root_handle) {
        root.add_entry("XCLIP_BASELINE", handle);
    }
    let owner = document.ensure_extension_dictionary(handle);
    let record_handle = document.allocate_handle();
    if let Some(ObjectType::Dictionary(dictionary)) = document.objects.get_mut(&owner) {
        dictionary.add_entry("ACAD_XREC_ROUNDTRIP", record_handle);
    }
    let mut record = XRecord::new();
    record.handle = record_handle;
    record.owner = owner;
    // Nonzero Z deliberately detects any accidental XY projection.
    record.entries = vec![
        XRecordEntry::string(102, "ACAD_INVERTEDCLIP_ROUNDTRIP"),
        XRecordEntry::new(10, XRecordValue::Point3D(1., 2., 3.)),
        XRecordEntry::new(10, XRecordValue::Point3D(4., 5., 6.)),
        XRecordEntry::string(102, "ACAD_INVERTEDCLIP_ROUNDTRIP_COMPARE"),
        XRecordEntry::new(10, XRecordValue::Point3D(0., 0., 7.)),
        XRecordEntry::new(10, XRecordValue::Point3D(8., 9., 10.)),
    ];
    let entries = record.entries.clone();
    document
        .objects
        .insert(record_handle, ObjectType::XRecord(record));
    for dwg in [false, true] {
        let read = physical(&document, dwg);
        let filter = read
            .objects
            .values()
            .find_map(|o| match o {
                ObjectType::SpatialFilter(f) => Some(f),
                _ => None,
            })
            .unwrap();
        let record = read
            .xrecord(filter.handle, "ACAD_XREC_ROUNDTRIP")
            .expect("owned inverted record");
        assert_eq!(record.entries, entries, "dwg={dwg}");
    }
}

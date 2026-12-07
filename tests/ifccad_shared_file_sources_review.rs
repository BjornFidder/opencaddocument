#![cfg(all(feature = "ifccad", feature = "mline-pilot"))]

/// Qualify the compact locally authored review project through production IO.
/// This is deliberately manual: ordinary CI does not generate review artifacts.
#[test]
#[ignore = "requires IFCCAD_SHARED_SOURCE_REVIEW pointing at the prepared project"]
fn shared_source_review_project_has_strict_native_and_physical_cad_readback() {
    use ifccad::*;
    use opencaddocument::{
        plot_style::{PlotStyleEntry, PlotStyleTable},
        Dwg, Dxf, Format, Ifccad,
    };
    let root = std::path::PathBuf::from(
        std::env::var_os("IFCCAD_SHARED_SOURCE_REVIEW").expect("prepared review directory"),
    );
    let mut table = PlotStyleTable::identity("review.stb");
    table.is_stb = true;
    table.named_entries.insert(
        "Normal".into(),
        PlotStyleEntry {
            name: "Normal".into(),
            ..Default::default()
        },
    );
    let bytes = table.to_bytes().unwrap();
    let checked = PlotStyleTable::from_bytes("review.stb", &bytes).unwrap();
    assert!(checked.is_stb);
    assert!(checked.named_entries.contains_key("Normal"));
    assert!(checked.load_warnings.is_empty());
    std::fs::write(root.join("PlotStyles/review.stb"), bytes).unwrap();
    for mode in ["colour", "named"] {
        let name = format!("Files-{mode}");
        let native = load_ifccad_bytes(
            &std::fs::read(root.join(format!("{name}.ifccad"))).unwrap(),
            Default::default(),
        )
        .unwrap()
        .into_document();
        validate_ifccad_document(&native).unwrap();
        let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
        let saved = Ifccad
            .export_ifccad_preserving(&imported.document, &mut context)
            .unwrap()
            .drawing;
        validate_ifccad_document(&saved).unwrap();
        for source in &native.external_sources {
            assert_eq!(
                saved.external_sources.iter().find(|s| s.id == source.id),
                Some(source)
            );
        }
        // The existing CAD route reallocates these consumer resource IDs.
        // This slice preserves the independent links, their settings and the
        // shared file-source ID; it does not add general resource-ID retention.
        assert_eq!(saved.table_data_links.len(), native.table_data_links.len());
        let ids = saved
            .table_data_links
            .iter()
            .map(|l| l.id)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), native.table_data_links.len());
        for link in &native.table_data_links {
            assert_eq!(
                saved
                    .table_data_links
                    .iter()
                    .find(|l| l.settings.name == link.settings.name)
                    .unwrap()
                    .settings,
                link.settings
            );
        }
        let cbor = encode_ifccad_cbor_document(&saved).unwrap();
        assert_eq!(
            load_ifccad_cbor_bytes(cbor.bytes(), Default::default())
                .unwrap()
                .document(),
            &saved
        );
        std::fs::write(root.join(format!("{name}.ifccad.cbor")), cbor.bytes()).unwrap();
        for (extension, codec) in [("dwg", &Dwg as &dyn Format), ("dxf", &Dxf as &dyn Format)] {
            let (bytes, _) = codec.write(&imported.document).unwrap();
            let (read, _) = codec.read(&bytes).unwrap();
            let back = Ifccad.export_ifccad(&read).unwrap().drawing;
            validate_ifccad_document(&back).unwrap();
            assert_eq!(back.table_data_links.len(), native.table_data_links.len());
            assert_eq!(back.plot_style_mode, native.plot_style_mode);
            let location = |drawing: &IfccadDocument, id: IfccadExternalSourceId| {
                drawing
                    .external_sources
                    .iter()
                    .find(|s| s.id == id)
                    .unwrap()
                    .location
                    .clone()
            };
            for link in &native.table_data_links {
                let expected = &link.settings;
                let actual = &back
                    .table_data_links
                    .iter()
                    .find(|l| l.settings.name == expected.name)
                    .unwrap()
                    .settings;
                assert_eq!(actual.adapter, expected.adapter);
                match (&actual.source, &expected.source) {
                    (
                        IfccadTableDataLinkSource::File {
                            source_id: a,
                            selection: a_selection,
                        },
                        IfccadTableDataLinkSource::File {
                            source_id: b,
                            selection: b_selection,
                        },
                    ) => {
                        assert_eq!(a_selection, b_selection);
                        assert_eq!(location(&back, *a), location(&native, *b));
                    }
                    (a, b) => assert_eq!(a, b),
                }
            }
            for style in &native.text_styles {
                let expected = &style.properties.font;
                let actual = &back
                    .text_styles
                    .iter()
                    .find(|s| s.name == style.name)
                    .unwrap()
                    .properties
                    .font;
                for (a, b) in [
                    (actual.primary_source, expected.primary_source),
                    (actual.big_font_source, expected.big_font_source),
                ] {
                    if let Some(b) = b {
                        assert_eq!(
                            location(&back, a.expect("CAD font file binding")),
                            location(&native, b)
                        );
                    }
                }
            }
            std::fs::write(root.join(format!("{name}.{extension}")), bytes).unwrap();
        }
        std::fs::write(
            root.join(format!("{name}-import-losses.txt")),
            imported
                .losses
                .iter()
                .map(|l| l.message.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
    }
}

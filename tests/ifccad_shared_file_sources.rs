#![cfg(all(feature = "ifccad", feature = "mline-pilot"))]
use ifccad::*;
use opencaddocument::{Document, Ifccad};

#[test]
fn native_font_kind_is_not_reinferred_from_its_filename_on_save() {
    let mut cad = Document::new();
    cad.text_styles.get_mut("Standard").unwrap().font_file = "explicit.ttf".into();
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let original = native
        .text_styles
        .iter()
        .find(|s| s.name == "Standard")
        .unwrap()
        .properties
        .font
        .primary_source
        .unwrap();
    // The native format declaration is independent of the locator suffix.
    native
        .external_sources
        .iter_mut()
        .find(|s| s.id == original)
        .unwrap()
        .source = IfccadExternalSourceContent::Shx {};
    validate_ifccad_document(&native).unwrap();
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(
        saved
            .text_styles
            .iter()
            .find(|s| s.name == "Standard")
            .unwrap()
            .properties
            .font
            .primary_source,
        Some(original)
    );
    assert_eq!(saved.external_sources, native.external_sources);
}

#[test]
fn saved_picture_font_bindings_keep_native_requests_and_materialize_cad_files() {
    let native = load_ifccad_bytes(
        include_bytes!("fixtures/shared-file-sources/saved-font.ifcx"),
        Default::default(),
    )
    .unwrap()
    .into_document();
    let graphic_font = |drawing: &IfccadDocument| {
        drawing
            .model
            .entities
            .iter()
            .find_map(|e| {
                let IfccadEntityKind::MultiLeader(m) = &e.as_native()?.kind else {
                    return None;
                };
                m.graphics
                    .as_ref()?
                    .commands
                    .iter()
                    .find_map(|command| match command {
                        IfccadLeaderGraphicCommand::Draw(IfccadLeaderGraphicPrimitive::Text(t)) => {
                            t.font.clone()
                        }
                        _ => None,
                    })
            })
            .unwrap()
    };
    let original = graphic_font(&native);
    assert_eq!(original.primary_source, Some(IfccadExternalSourceId(2)));
    assert_eq!(original.big_font_source, Some(IfccadExternalSourceId(1)));
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(graphic_font(&saved), original);
    // The fixture's raw txt.shx style can acquire its own explicit dependency;
    // every pre-existing descriptor and the picture's bindings stay exact.
    for source in &native.external_sources {
        assert_eq!(
            saved.external_sources.iter().find(|s| s.id == source.id),
            Some(source)
        );
    }
    for format in ["dwg", "dxf"] {
        use opencaddocument::{Dwg, Dxf, Format};
        let codec: &dyn Format = if format == "dwg" { &Dwg } else { &Dxf };
        let (bytes, _) = codec.write(&imported.document).unwrap();
        let (cad, _) = codec.read(&bytes).unwrap();
        let back = Ifccad.export_ifccad(&cad).unwrap().drawing;
        let font = graphic_font(&back);
        let source = back
            .external_sources
            .iter()
            .find(|s| Some(s.id) == font.primary_source)
            .unwrap();
        assert_eq!(
            source.location,
            IfccadExternalSourceLocation::UriReference {
                uri: "../Fonts/face.ttf".into()
            }
        );
        let source = back
            .external_sources
            .iter()
            .find(|s| Some(s.id) == font.big_font_source)
            .unwrap();
        assert_eq!(
            source.location,
            IfccadExternalSourceLocation::SearchFileName {
                file_name: "shared.shx".into()
            }
        );
    }
}

fn link(cad: &mut Document, name: &str, adapter: &str, connection: &str) {
    use opencaddocument::objects::{ClassObject, ClassObjectData, DataLink, ObjectType};
    let owner = cad.ensure_subdictionary("ACAD_DATALINK");
    let handle = cad.allocate_handle();
    if let Some(ObjectType::Dictionary(dictionary)) = cad.objects.get_mut(&owner) {
        dictionary.insert(name, handle);
    }
    cad.objects.insert(
        handle,
        ObjectType::ClassObject(ClassObject {
            handle,
            owner,
            reactors: vec![owner],
            data: ClassObjectData::DataLink(Box::new(DataLink {
                data_adapter: adapter.into(),
                connection_string: connection.into(),
                hard_owner: owner,
                ..Default::default()
            })),
            ..Default::default()
        }),
    );
}

#[test]
fn multileader_default_font_binding_survives_native_save() {
    use opencaddocument::objects::{MultiLeaderStyle, ObjectType};
    let mut cad = Document::new();
    let mut style = MultiLeaderStyle::new("File default");
    style.handle = cad.allocate_handle();
    style.default_text = r"{\F../Fonts/default.shx;Default}".into();
    cad.objects
        .insert(style.handle, ObjectType::MultiLeaderStyle(Box::new(style)));
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let default = &mut native
        .multi_leader_styles
        .iter_mut()
        .find(|s| s.name == "File default")
        .unwrap()
        .default_m_text;
    if let ifccad::text::MTextInline::Run {
        character_format, ..
    } = &mut default.content[0].inlines[0]
    {
        let font = character_format.font.as_mut().unwrap();
        font.big_font_source = font.primary_source;
    }
    let get = |d: &IfccadDocument| {
        d.multi_leader_styles
            .iter()
            .find(|s| s.name == "File default")
            .unwrap()
            .default_m_text
            .clone()
    };
    let original = get(&native);
    let font = match &original.content[0].inlines[0] {
        ifccad::text::MTextInline::Run {
            character_format, ..
        } => character_format.font.as_ref().unwrap(),
        _ => panic!("font run"),
    };
    assert!(font.primary_source.is_some());
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    assert!(imported
        .losses
        .iter()
        .any(|entry| entry.message.contains("bigFontSource")
            && entry.message.contains("MText grammar")));
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(get(&saved), original);
    assert_eq!(saved.external_sources, native.external_sources);
}

#[test]
fn table_files_keep_selection_and_unknown_connections_exactly() {
    let cases = [
        (
            "Excel",
            "AcExcel",
            r"..\Data\book.xlsx!Sheet!A1:B2",
            Some("Sheet!A1:B2"),
        ),
        ("Empty", "AcExcel", r"..\Data\book.xlsx!", Some("")),
        (
            "Extract",
            "OpenCADStudio.DataExtraction.DataLinkAdapter",
            r"..\Data\list.dxe",
            None,
        ),
        ("Unknown", "ThirdParty", "opaque:book.xlsx!A1?x=1", None),
        ("Ambiguous", "AcExcel", "book!draft.xlsx!Sheet", None),
    ];
    let mut cad = Document::new();
    for (name, adapter, connection, _) in cases {
        link(&mut cad, name, adapter, connection);
    }
    let native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    for (name, _, connection, selection) in cases {
        let settings = &native
            .table_data_links
            .iter()
            .find(|l| l.settings.name == name)
            .unwrap()
            .settings;
        match (&settings.source, name) {
            (
                IfccadTableDataLinkSource::File {
                    source_id,
                    selection: actual,
                },
                "Excel" | "Empty" | "Extract",
            ) => {
                assert_eq!(actual.as_deref(), selection);
                assert!(matches!(
                    native
                        .external_sources
                        .iter()
                        .find(|s| s.id == *source_id)
                        .unwrap()
                        .source,
                    IfccadExternalSourceContent::DataFile {}
                ));
            }
            (
                IfccadTableDataLinkSource::AdapterConnection { connection: actual },
                "Unknown" | "Ambiguous",
            ) => assert_eq!(actual, connection),
            _ => panic!("unexpected table source: {name}: {:?}", settings.source),
        }
    }
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    for (_, adapter, connection, _) in cases {
        assert!(imported.document.objects.values().any(|o| matches!(o,
            opencaddocument::objects::ObjectType::ClassObject(c) if matches!(&c.data,
                opencaddocument::objects::ClassObjectData::DataLink(l) if l.data_adapter == adapter && l.connection_string == connection))));
    }
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(saved.external_sources, native.external_sources);
    // Equal filenames used by distinct CAD consumers are not identity evidence.
    let a = &native
        .table_data_links
        .iter()
        .find(|l| l.settings.name == "Excel")
        .unwrap()
        .settings
        .source;
    let b = &native
        .table_data_links
        .iter()
        .find(|l| l.settings.name == "Empty")
        .unwrap()
        .settings
        .source;
    match (a, b) {
        (
            IfccadTableDataLinkSource::File { source_id: a, .. },
            IfccadTableDataLinkSource::File { source_id: b, .. },
        ) => assert_ne!(a, b),
        _ => unreachable!(),
    }
}

#[test]
fn an_unqualified_table_path_mode_cannot_demote_a_native_file_binding() {
    let mut cad = Document::new();
    link(
        &mut cad,
        "Relative file",
        "AcExcel",
        r"..\Data\book.xlsx!Sheet!A1:B2",
    );
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    assert!(matches!(
        native.table_data_links[0].settings.source,
        IfccadTableDataLinkSource::File { .. }
    ));
    native.table_data_links[0].settings.path_option = 1;
    validate_ifccad_document(&native).unwrap();
    assert!(
        Ifccad.import_ifccad_preserving(&native).is_err(),
        "a CAD path mode that would become an opaque connection must be refused explicitly"
    );
}

#[test]
fn plot_sources_keep_full_cad_paths_and_native_hashes() {
    use opencaddocument::objects::ObjectType;
    for (color, request) in [
        (true, r"..\Plot styles\review.ctb"),
        (false, r"C:\Plot styles\review.stb"),
    ] {
        let mut cad = Document::new();
        cad.header.plotstyle_mode = color;
        let layout = cad
            .objects
            .values_mut()
            .find_map(|o| match o {
                ObjectType::Layout(l) if l.name == "Layout1" => Some(l),
                _ => None,
            })
            .unwrap();
        layout.plot_style_sheet = request.into();
        let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
        let source_id = native.plot_styles.layout_sources[&native.paper_layouts[0].id];
        let source = native
            .external_sources
            .iter_mut()
            .find(|s| s.id == source_id)
            .unwrap();
        match &mut source.source {
            IfccadExternalSourceContent::Ctb { sha256 }
            | IfccadExternalSourceContent::Stb { sha256 } => *sha256 = Some("ab".repeat(32)),
            _ => panic!("plot source"),
        }
        let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
        assert!(imported.document.objects.values().any(|o| matches!(o,ObjectType::Layout(l) if l.name == "Layout1" && l.plot_style_sheet == request)));
        let saved = Ifccad
            .export_ifccad_preserving(&imported.document, &mut context)
            .unwrap()
            .drawing;
        assert_eq!(saved.external_sources, native.external_sources);
    }
}

#[test]
fn an_unqualified_plot_uri_cannot_silently_lose_its_layout_binding() {
    use opencaddocument::objects::ObjectType;
    let mut cad = Document::new();
    cad.objects
        .values_mut()
        .find_map(|o| match o {
            ObjectType::Layout(l) if l.name == "Layout1" => Some(l),
            _ => None,
        })
        .unwrap()
        .plot_style_sheet = "proof.ctb".into();
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let id = native.plot_styles.layout_sources[&native.paper_layouts[0].id];
    native
        .external_sources
        .iter_mut()
        .find(|s| s.id == id)
        .unwrap()
        .location = IfccadExternalSourceLocation::UriReference {
        uri: "https://example.invalid/proof.ctb".into(),
    };
    validate_ifccad_document(&native).unwrap();
    assert!(Ifccad.import_ifccad(&native).is_err());
    assert!(Ifccad.import_ifccad_preserving(&native).is_err());
}

#[test]
fn picked_plot_metadata_uses_the_layout_binding_without_global_deduplication() {
    use opencaddocument::objects::ObjectType;
    for shared in [false, true] {
        let mut cad = Document::new();
        let layout = cad
            .objects
            .values_mut()
            .find_map(|o| match o {
                ObjectType::Layout(l) if l.name == "Layout1" => Some(l),
                _ => None,
            })
            .unwrap();
        layout.plot_style_sheet = "review.ctb".into();
        let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
        let paper = native.paper_layouts[0].id;
        let original_id = native.plot_styles.layout_sources[&paper];
        if shared {
            native
                .plot_styles
                .layout_sources
                .insert(native.model.id, original_id);
        }
        let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
        let owner = imported
            .document
            .objects
            .values()
            .find_map(|o| match o {
                ObjectType::Layout(l) if l.name == "Layout1" => Some(l.handle),
                _ => None,
            })
            .unwrap();
        let mut selected = native
            .external_sources
            .iter()
            .find(|s| s.id == original_id)
            .unwrap()
            .clone();
        selected.source = IfccadExternalSourceContent::Ctb {
            sha256: Some("ab".repeat(32)),
        };
        let bound = context.bind_plot_style_source(owner, &selected).unwrap();
        let first = Ifccad
            .export_ifccad_preserving(&imported.document, &mut context)
            .unwrap()
            .drawing;
        let second = Ifccad
            .export_ifccad_preserving(&imported.document, &mut context)
            .unwrap()
            .drawing;
        assert_eq!(first.external_sources, second.external_sources);
        assert_eq!(
            first.plot_styles.layout_sources[&first.paper_layouts[0].id],
            bound
        );
        assert_eq!(
            first
                .external_sources
                .iter()
                .find(|s| s.id == bound)
                .unwrap()
                .source
                .sha256(),
            Some("ab".repeat(32).as_str())
        );
        if shared {
            assert_ne!(bound, original_id);
            assert_eq!(
                first.plot_styles.layout_sources[&first.model.id],
                original_id
            );
            assert!(first
                .external_sources
                .iter()
                .find(|s| s.id == original_id)
                .unwrap()
                .source
                .sha256()
                .is_none());
        } else {
            assert_eq!(bound, original_id);
        }
    }
}

#[test]
fn inline_file_binding_uses_the_source_and_survives_native_save() {
    use opencaddocument::{entities::MText, EntityType};
    let mut cad = Document::new();
    let mut text = MText::new();
    text.value = r"{\F../Fonts/inline.shx;Review}".into();
    cad.add_entity(EntityType::MText(Box::new(text))).unwrap();
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let font = native
        .model
        .entities
        .iter_mut()
        .find_map(|e| match &mut e.as_native_mut()?.kind {
            IfccadEntityKind::MText(t) => {
                t.content[0]
                    .inlines
                    .iter_mut()
                    .find_map(|inline| match inline {
                        ifccad::text::MTextInline::Run {
                            character_format, ..
                        } => character_format.font.as_mut(),
                        _ => None,
                    })
            }
            _ => None,
        })
        .unwrap();
    let source = font
        .primary_source
        .expect("inline font must use the common registry");
    font.cad_font_name = Some("stale.shx".into());
    font.big_font_source = Some(source);
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    assert!(imported
        .losses
        .iter()
        .any(|entry| entry.message.contains("bigFontSource")
            && entry.message.contains("MText grammar")));
    let text = imported
        .document
        .entities()
        .find_map(|e| match e {
            EntityType::MText(t) => Some(t),
            _ => None,
        })
        .unwrap();
    assert!(text.value.contains("../Fonts/inline.shx"));
    assert!(!text.value.contains("stale.shx"));
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    let font = saved
        .model
        .entities
        .iter()
        .find_map(|e| match &e.as_native()?.kind {
            IfccadEntityKind::MText(t) => {
                t.content[0].inlines.iter().find_map(|inline| match inline {
                    ifccad::text::MTextInline::Run {
                        character_format, ..
                    } => character_format.font.as_ref(),
                    _ => None,
                })
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(font.primary_source, Some(source));
    assert_eq!(font.cad_font_name.as_deref(), Some("stale.shx"));
    assert_eq!(font.big_font_source, Some(source));
}

#[test]
fn inherited_file_font_keeps_its_identity_after_a_word_edit() {
    use opencaddocument::{entities::MText, EntityType};
    let mut cad = Document::new();
    let mut text = MText::new();
    text.value = r"{\F../Fonts/inherited.shx;Review}".into();
    cad.add_entity(EntityType::MText(Box::new(text))).unwrap();
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let text = native
        .model
        .entities
        .iter_mut()
        .find_map(|e| match &mut e.as_native_mut()?.kind {
            IfccadEntityKind::MText(t) => Some(t),
            _ => None,
        })
        .unwrap();
    let font = match &mut text.content[0].inlines[0] {
        ifccad::text::MTextInline::Run {
            character_format, ..
        } => character_format.font.take().unwrap(),
        _ => panic!("font run"),
    };
    let source_id = font.primary_source;
    text.character_format.font = Some(font);
    let (mut imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    let target = *imported
        .entity_handles
        .get(&native.model.entities[0].id())
        .unwrap();
    let Some(EntityType::MText(text)) = imported.document.get_entity_mut(target) else {
        panic!("MText");
    };
    text.value = text.value.replace("Review", "Edited");
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    let text = saved
        .model
        .entities
        .iter()
        .find_map(|e| match &e.as_native()?.kind {
            IfccadEntityKind::MText(t) => Some(t),
            _ => None,
        })
        .unwrap();
    let font = match &text.content[0].inlines[0] {
        ifccad::text::MTextInline::Run {
            character_format, ..
        } => character_format.font.as_ref().unwrap(),
        _ => panic!("font run"),
    };
    assert_eq!(font.primary_source, source_id);
    assert_eq!(saved.external_sources, native.external_sources);
}

#[test]
fn ambiguous_merged_font_scopes_report_identity_loss_after_editing() {
    use opencaddocument::{entities::MText, EntityType};
    let mut cad = Document::new();
    let mut text = MText::new();
    text.value = r"{\Fshared.shx;First}".into();
    cad.add_entity(EntityType::MText(Box::new(text))).unwrap();
    let mut native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let first = native.external_sources[0].clone();
    let second_id = native.id_counters.allocate_external_source_id().unwrap();
    let mut second = first.clone();
    second.id = second_id;
    second.name = "Independent identity".into();
    native.external_sources.push(second);
    let text = native
        .model
        .entities
        .iter_mut()
        .find_map(|e| match &mut e.as_native_mut()?.kind {
            IfccadEntityKind::MText(t) => Some(t),
            _ => None,
        })
        .unwrap();
    let mut second_run = text.content[0].inlines[0].clone();
    let ifccad::text::MTextInline::Run {
        text: word,
        character_format,
    } = &mut second_run
    else {
        panic!("run");
    };
    *word = "Second".into();
    character_format.font.as_mut().unwrap().primary_source = Some(second_id);
    text.content[0].inlines.push(second_run);
    let (mut imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    let handle = *imported
        .entity_handles
        .get(&native.model.entities[0].id())
        .unwrap();
    let Some(EntityType::MText(text)) = imported.document.get_entity_mut(handle) else {
        panic!("MText");
    };
    text.value = text.value.replace("First", "Edited");
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap();
    assert!(saved
        .losses
        .iter()
        .any(|loss| loss.message.contains("ambiguous") && loss.message.contains("font")));
    assert!(saved.drawing.external_sources.contains(&first));
    assert!(saved
        .drawing
        .external_sources
        .iter()
        .any(|s| s.id == second_id));
}

#[test]
fn style_file_roles_have_scoped_sources_and_do_not_become_xrefs() {
    let mut cad = Document::new();
    let style = cad.text_styles.get_mut("Standard").unwrap();
    style.font_file = r"..\Fonts\simplex.shx".into();
    style.big_font_file = r"..\Fonts\big.shx".into();
    let native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    validate_ifccad_document(&native).unwrap();
    let font = &native
        .text_styles
        .iter()
        .find(|s| s.name == "Standard")
        .unwrap()
        .properties
        .font;
    let primary = font.primary_source.expect("primary file binding");
    let big = font.big_font_source.expect("Big Font file binding");
    assert_ne!(primary, big);
    assert!(native
        .external_sources
        .iter()
        .all(|s| matches!(s.source, IfccadExternalSourceContent::Shx {})));
    assert_eq!(
        native
            .external_sources
            .iter()
            .find(|s| s.id == primary)
            .unwrap()
            .location,
        IfccadExternalSourceLocation::UriReference {
            uri: "../Fonts/simplex.shx".into()
        }
    );
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    assert!(!imported
        .document
        .block_records
        .iter()
        .any(|r| r.flags.is_xref || r.flags.is_xref_overlay));
    let style = imported.document.text_styles.get("Standard").unwrap();
    assert_eq!(style.font_file, r"..\Fonts\simplex.shx");
    assert_eq!(style.big_font_file, r"..\Fonts\big.shx");
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(saved.external_sources, native.external_sources);
    let saved_font = &saved
        .text_styles
        .iter()
        .find(|s| s.name == "Standard")
        .unwrap()
        .properties
        .font;
    assert_eq!(saved_font.primary_source, Some(primary));
    assert_eq!(saved_font.big_font_source, Some(big));
}

#[test]
fn font_file_edit_and_undo_reuse_the_original_consumer_identity() {
    let mut cad = Document::new();
    cad.text_styles.get_mut("Standard").unwrap().font_file = "original.shx".into();
    let native = Ifccad.export_ifccad(&cad).unwrap().drawing;
    let font_id = |d: &IfccadDocument| {
        d.text_styles
            .iter()
            .find(|s| s.name == "Standard")
            .unwrap()
            .properties
            .font
            .primary_source
            .unwrap()
    };
    let original = font_id(&native);
    let (mut imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    imported
        .document
        .text_styles
        .get_mut("Standard")
        .unwrap()
        .font_file = "replacement.shx".into();
    let replacement = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_ne!(font_id(&replacement), original);
    imported
        .document
        .text_styles
        .get_mut("Standard")
        .unwrap()
        .font_file = "original.shx".into();
    let undone = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(font_id(&undone), original);
    assert_eq!(
        undone.external_sources.len(),
        replacement.external_sources.len()
    );
}

#[test]
fn file_only_font_and_unused_source_survive_native_editing() {
    let mut native = Ifccad.export_ifccad(&Document::new()).unwrap().drawing;
    let used = native.id_counters.allocate_external_source_id().unwrap();
    let unused = native.id_counters.allocate_external_source_id().unwrap();
    for (id, uri) in [
        (used, "../Fonts/%73implex.shx"),
        (unused, "../Fonts/unused.shx"),
    ] {
        native.external_sources.push(IfccadExternalSource {
            id,
            name: format!("File {}", id.0),
            location: IfccadExternalSourceLocation::UriReference { uri: uri.into() },
            cad_path_spelling: None,
            source: IfccadExternalSourceContent::Shx {},
        });
    }
    native
        .text_styles
        .iter_mut()
        .find(|s| s.name == "Standard")
        .unwrap()
        .properties
        .font = ifccad::text::FontRequest {
        primary_source: Some(used),
        ..Default::default()
    };
    let cad_delivery = Ifccad.import_ifccad(&native).unwrap();
    assert!(cad_delivery.losses.iter().any(|loss| loss
        .message
        .contains(&format!("externalSource/{}", unused.0))
        && loss.message.contains("unused")));
    let (imported, mut context) = Ifccad.import_ifccad_preserving(&native).unwrap();
    let saved = Ifccad
        .export_ifccad_preserving(&imported.document, &mut context)
        .unwrap()
        .drawing;
    assert_eq!(saved.external_sources, native.external_sources);
    assert_eq!(
        saved
            .text_styles
            .iter()
            .find(|s| s.name == "Standard")
            .unwrap()
            .properties
            .font,
        native
            .text_styles
            .iter()
            .find(|s| s.name == "Standard")
            .unwrap()
            .properties
            .font
    );
}

//! Typed font consumers, including text embedded in saved pictures.
use super::*;
use ifccad::*;

pub(super) fn may_have_fonts(kind: &IfccadEntityKind) -> bool {
    matches!(
        kind,
        IfccadEntityKind::MText(_)
            | IfccadEntityKind::Dimension(_)
            | IfccadEntityKind::Table(_)
            | IfccadEntityKind::MultiLeader(_)
            | IfccadEntityKind::AttributeDefinition(_)
            | IfccadEntityKind::BlockInstance { .. }
            | IfccadEntityKind::Leader(_)
            | IfccadEntityKind::Tolerance(_)
    )
}

pub(super) fn has_file_bindings(
    character: &ifccad::text::CharacterFormat<IfccadColor>,
    content: &[ifccad::text::MTextParagraph<IfccadColor>],
) -> bool {
    use ifccad::text::MTextInline;
    let bound = |format: &ifccad::text::CharacterFormat<IfccadColor>| {
        format
            .font
            .as_ref()
            .is_some_and(|font| font.primary_source.is_some() || font.big_font_source.is_some())
    };
    bound(character)
        || content.iter().any(|paragraph| {
            bound(&paragraph.character_format)
                || paragraph.inlines.iter().any(|inline| match inline {
                    MTextInline::Run {
                        character_format, ..
                    } => bound(character_format),
                    MTextInline::Stack(stack) => bound(&stack.character_format),
                    _ => false,
                })
        })
}

pub(super) fn formats(
    character: &mut ifccad::text::CharacterFormat<IfccadColor>,
    content: &mut [ifccad::text::MTextParagraph<IfccadColor>],
    mut visit: impl FnMut(&mut FontRequest, &str) -> Result<(), Error>,
) -> Result<(), Error> {
    use ifccad::text::MTextInline;
    if let Some(font) = &mut character.font {
        visit(font, "characterFormat/font")?;
    }
    for (p, paragraph) in content.iter_mut().enumerate() {
        if let Some(font) = &mut paragraph.character_format.font {
            visit(font, &format!("content/{p}/characterFormat/font"))?;
        }
        for (i, inline) in paragraph.inlines.iter_mut().enumerate() {
            let format = match inline {
                MTextInline::Run {
                    character_format, ..
                } => character_format,
                MTextInline::Stack(stack) => &mut stack.character_format,
                _ => continue,
            };
            if let Some(font) = &mut format.font {
                visit(
                    font,
                    &format!("content/{p}/inlines/{i}/characterFormat/font"),
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn texts(
    kind: &mut IfccadEntityKind,
    mut visit: impl FnMut(&mut IfccadMText, &str) -> Result<(), Error>,
) -> Result<(), Error> {
    fn picture(
        picture: &mut Option<IfccadDimensionGraphics>,
        path: &str,
        visit: &mut impl FnMut(&mut IfccadMText, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if let Some(picture) = picture {
            for (i, part) in picture.parts.iter_mut().enumerate() {
                if let IfccadDimensionGraphicsKind::MText(text) = &mut part.kind {
                    visit(text, &format!("{path}/parts/{i}/mText"))?;
                }
            }
        }
        Ok(())
    }
    fn presentation(
        p: &mut IfccadMultiLeaderPresentation,
        path: &str,
        visit: &mut impl FnMut(&mut IfccadMText, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if let Some(content) = &mut p.content.m_text {
            visit(&mut content.text, &format!("{path}/content/mText"))?;
        }
        Ok(())
    }
    match kind {
        IfccadEntityKind::MText(text) => visit(text, "mText")?,
        IfccadEntityKind::AttributeDefinition(a) => {
            if let Some(m) = &mut a.m_text {
                visit(&mut m.text, "attribute/mText")?;
            }
        }
        IfccadEntityKind::BlockInstance { attributes, .. } => {
            for a in attributes {
                if let Some(m) = &mut a.value.m_text {
                    visit(&mut m.text, &format!("attribute/{}/mText", a.id))?;
                }
            }
        }
        IfccadEntityKind::Dimension(d) => {
            picture(&mut d.graphics, "graphics", &mut visit)?;
            if let Some(annotation) = &mut d.annotation {
                for c in &mut annotation.contexts {
                    if let Some(p) = &mut c.presentation {
                        picture(
                            &mut p.graphics,
                            &format!("annotation/scale{}/graphics", c.key.scale_id.0),
                            &mut visit,
                        )?;
                    }
                }
            }
        }
        IfccadEntityKind::Table(t) => picture(&mut t.graphics, "graphics", &mut visit)?,
        IfccadEntityKind::MultiLeader(m) => {
            presentation(&mut m.presentation, "presentation", &mut visit)?;
            if let Some(annotation) = &mut m.annotation {
                for c in &mut annotation.contexts {
                    if let Some(p) = &mut c.presentation {
                        presentation(
                            p,
                            &format!("annotation/scale{}", c.key.scale_id.0),
                            &mut visit,
                        )?;
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn graphic_fonts(
    kind: &mut IfccadEntityKind,
    mut visit: impl FnMut(&mut IfccadLeaderGraphicFont, &str) -> Result<(), Error>,
) -> Result<(), Error> {
    let graphics = match kind {
        IfccadEntityKind::Leader(v) => &mut v.graphics,
        IfccadEntityKind::MultiLeader(v) => &mut v.graphics,
        IfccadEntityKind::Tolerance(v) => &mut v.graphics,
        _ => return Ok(()),
    };
    if let Some(graphics) = graphics {
        for (i, command) in graphics.commands.iter_mut().enumerate() {
            if let IfccadLeaderGraphicCommand::Draw(IfccadLeaderGraphicPrimitive::Text(text)) =
                command
            {
                if let Some(font) = &mut text.font {
                    visit(font, &format!("graphics/commands/{i}/font"))?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn materialize_text(names: &Names, text: &IfccadMText) -> Result<IfccadMText, Error> {
    let mut result = text.clone();
    formats(
        &mut result.character_format,
        &mut result.content,
        |font, _| {
            *font = file_sources::materialize_font_sources(&names.file_sources, font)?;
            if font.primary_source.is_some() {
                font.cad_font_name = font.cad_font_name.take().map(|p| p.replace('\\', "/"));
            }
            Ok(())
        },
    )?;
    Ok(result)
}

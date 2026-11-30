//! Compatibility census for common-only families not yet inventoried by the
//! pinned codec. Geometry has no handles (see exhaustive field_coverage guards).
//! The codec still inventories the exact common state and every other carrier.
use super::*;

pub(super) fn reserve(
    doc: &mut Document,
    count: usize,
) -> Result<crate::HandleReservation, crate::HandleReservationError> {
    if count == 0 {
        return doc.try_reserve_handles(0);
    }
    let originals: Option<Vec<_>> = doc
        .entities()
        .filter(|e| {
            matches!(
                e,
                EntityType::Spline(_) | EntityType::Ray(_) | EntityType::XLine(_)
            )
        })
        .map(|e| {
            let handle = e.common().handle;
            let original = doc.get_entity_arc(handle)?;
            std::ptr::eq(e, original.as_ref()).then_some((handle, original))
        })
        .collect();
    // Validate the entire projection before changing any image. A stale lookup
    // or duplicate identity remains the unchanged codec census's responsibility.
    let Some(originals) = originals else {
        return doc.try_reserve_handles(count);
    };
    let mut saved = Vec::with_capacity(originals.len());
    for (handle, original) in originals {
        super::super::field_coverage::check(&original);
        let mut proxy = crate::entities::Point::new();
        proxy.common = original.common().clone();
        // EntityCommon::clone deliberately drops raw_record; census must see it.
        proxy.common.raw_record = original.common().raw_record.clone();
        let previous = doc
            .replace_entity_arc(handle, std::sync::Arc::new(EntityType::Point(proxy)))
            .expect("same identity");
        saved.push((handle, previous));
    }
    let result = doc.try_reserve_handles(count);
    // Restore exact shared originals on both success and failure.
    for (handle, original) in saved {
        doc.replace_entity_arc(handle, original)
            .expect("census does not change identities");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_handles_remain_protected_and_exact_images_are_restored() {
        let mut doc = Document::new();
        let mut e = EntityType::Ray(crate::entities::Ray::new(Vector3::ZERO, Vector3::UNIT_X));
        let high = Handle::new((1u64 << 53) + 23);
        e.common_mut().reactors.push(high);
        let h = doc.add_entity(e).unwrap();
        let before = doc.get_entity_arc(h).unwrap();
        let reserved = reserve(&mut doc, 2).unwrap();
        assert!(reserved.get(0).unwrap().value() > high.value());
        assert!(std::sync::Arc::ptr_eq(
            &before,
            &doc.get_entity_arc(h).unwrap()
        ));
    }
    #[test]
    fn unqualified_common_is_not_hidden_by_geometry_projection() {
        let mut doc = Document::new();
        let mut e = EntityType::XLine(crate::entities::XLine::new(Vector3::ZERO, Vector3::UNIT_X));
        e.common_mut().graphic_data = Some(vec![1, 2, 3]);
        let h = doc.add_entity(e).unwrap();
        let before = doc.get_entity_arc(h).unwrap();
        let floor = doc.next_handle();
        let seed = doc.header.handle_seed;
        assert!(matches!(
            reserve(&mut doc, 1),
            Err(crate::HandleReservationError::UninspectableData { .. })
        ));
        assert!(std::sync::Arc::ptr_eq(
            &before,
            &doc.get_entity_arc(h).unwrap()
        ));
        assert_eq!(doc.next_handle(), floor);
        assert_eq!(doc.header.handle_seed, seed);
    }
}

use super::*;
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Eligibility {
    Unchanged,
    Translation,
    Blocked(&'static str),
}

pub(super) fn correspondence(baseline: &PolylineBaseline, current: &LwPolyline) -> Eligibility {
    let Ok(live) = PolylineBaseline::from_projected(current) else {
        return Eligibility::Blocked("invalid current geometry");
    };
    if baseline == &live {
        return Eligibility::Unchanged;
    }
    if baseline.vertices.len() != live.vertices.len()
        || baseline.bulges != live.bulges
        || baseline.widths != live.widths
        || baseline.closed != live.closed
        || baseline.plinegen != live.plinegen
        || baseline.thickness != live.thickness
        || baseline.normal != live.normal
    {
        return Eligibility::Blocked("geometry/topology changed beyond uniform translation");
    }
    let unique = |points: &[[u64; 2]]| {
        let canonical = |b: u64| if f64::from_bits(b) == 0.0 { 0 } else { b };
        points
            .iter()
            .map(|p| [canonical(p[0]), canonical(p[1])])
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            == points.len()
    };
    if !unique(&baseline.vertices) || !unique(&live.vertices) {
        return Eligibility::Blocked("ambiguous repeated vertices");
    }
    let dx = f64::from_bits(live.vertices[0][0]) - f64::from_bits(baseline.vertices[0][0]);
    let dy = f64::from_bits(live.vertices[0][1]) - f64::from_bits(baseline.vertices[0][1]);
    let dz = f64::from_bits(live.elevation) - f64::from_bits(baseline.elevation);
    if ![dx, dy, dz].iter().all(|v| v.is_finite())
        || [dx, dy, dz].iter().all(|v| *v == 0.0)
        || (f64::from_bits(baseline.elevation) + dz).to_bits() != live.elevation
        || baseline.vertices.iter().zip(&live.vertices).any(|(a, b)| {
            (f64::from_bits(a[0]) + dx).to_bits() != b[0]
                || (f64::from_bits(a[1]) + dy).to_bits() != b[1]
        })
    {
        return Eligibility::Blocked("exact uniform translation could not be proven");
    }
    Eligibility::Translation
}

#[cfg(test)]
mod tests {
    use super::*;
    fn current(xs: &[f64]) -> LwPolyline {
        let mut p = LwPolyline::new();
        p.vertices = xs
            .iter()
            .map(|x| LwVertex::new(Vector2::new(*x, 0.0)))
            .collect();
        p
    }
    #[test]
    fn unchanged_and_exact_uniform_translation_are_distinct() {
        let p = current(&[0.0, 12.0, 24.0]);
        let b = PolylineBaseline::from_projected(&p).unwrap();
        assert!(matches!(correspondence(&b, &p), Eligibility::Unchanged));
        let mut moved = current(&[8.0, 20.0, 32.0]);
        moved.elevation = 3.0;
        assert!(matches!(
            correspondence(&b, &moved),
            Eligibility::Translation
        ));
    }
    #[test]
    fn repeated_points_only_allow_unchanged_state() {
        let p = current(&[0.0, 0.0, 12.0]);
        let b = PolylineBaseline::from_projected(&p).unwrap();
        assert!(matches!(correspondence(&b, &p), Eligibility::Unchanged));
        assert!(matches!(
            correspondence(&b, &current(&[8.0, 8.0, 20.0])),
            Eligibility::Blocked(_)
        ));
        let distinct = PolylineBaseline::from_projected(&current(&[0.0, 1e-100])).unwrap();
        assert!(matches!(
            correspondence(&distinct, &current(&[1e16, 1e16])),
            Eligibility::Blocked(_)
        ));
    }
    #[test]
    fn rounding_signed_zero_and_nonfinite_current_do_not_guess() {
        let b = PolylineBaseline::from_projected(&current(&[1e16, 1e16 + 4.0])).unwrap();
        assert!(matches!(
            correspondence(&b, &current(&[1.0, 5.0])),
            Eligibility::Blocked(_)
        ));
        let b = PolylineBaseline::from_projected(&current(&[-0.0, 12.0])).unwrap();
        assert!(matches!(
            correspondence(&b, &current(&[0.0, 12.0])),
            Eligibility::Blocked(_)
        ));
        assert!(matches!(
            correspondence(&b, &current(&[f64::INFINITY, 12.0])),
            Eligibility::Blocked(_)
        ));
        let p = current(&[0.0, 12.0]);
        let b = PolylineBaseline::from_projected(&p).unwrap();
        let mut changed_normal = p;
        changed_normal.normal.x = -0.0;
        assert!(matches!(
            correspondence(&b, &changed_normal),
            Eligibility::Blocked(_)
        ));
    }
}

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PolylineBaseline {
    pub vertices: Vec<[u64; 2]>,
    pub bulges: Vec<u64>,
    pub widths: Vec<[u64; 2]>,
    pub closed: bool,
    pub plinegen: bool,
    pub elevation: u64,
    pub thickness: u64,
    pub normal: [u64; 3],
}
impl PolylineBaseline {
    pub fn from_projected(value: &LwPolyline) -> Result<Self, Error> {
        let result = Self {
            vertices: value
                .vertices
                .iter()
                .map(|v| [v.location.x.to_bits(), v.location.y.to_bits()])
                .collect(),
            bulges: value.vertices.iter().map(|v| v.bulge.to_bits()).collect(),
            widths: value
                .vertices
                .iter()
                .map(|v| {
                    if value.constant_width != 0.0 {
                        [value.constant_width.to_bits(); 2]
                    } else {
                        [v.start_width.to_bits(), v.end_width.to_bits()]
                    }
                })
                .collect(),
            closed: value.is_closed,
            plinegen: value.plinegen,
            elevation: value.elevation.to_bits(),
            thickness: value.thickness.to_bits(),
            normal: [
                value.normal.x.to_bits(),
                value.normal.y.to_bits(),
                value.normal.z.to_bits(),
            ],
        };
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), Error> {
        if self.vertices.len() < 2
            || self.vertices.len() != self.bulges.len()
            || self.vertices.len() != self.widths.len()
            || !self
                .vertices
                .iter()
                .flatten()
                .chain(&self.bulges)
                .chain(self.widths.iter().flatten())
                .chain([&self.elevation, &self.thickness])
                .chain(&self.normal)
                .all(|b| f64::from_bits(*b).is_finite())
            || self
                .widths
                .iter()
                .flatten()
                .any(|b| f64::from_bits(*b) < 0.0)
            || self.normal.iter().all(|b| f64::from_bits(*b) == 0.0)
        {
            return Err(error("invalid baseline geometry/counts"));
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        rmp_serde::to_vec_named(self).map_err(error)
    }
    pub fn decode(payload: &[u8], baseline: &[u8]) -> Result<Self, Error> {
        crate::selection_storage::supplement_budget(payload, baseline).map_err(error)?;
        let mut d = rmp_serde::Deserializer::new(baseline);
        let result =
            Self::deserialize(crate::selection_storage::strict::Strict(&mut d)).map_err(error)?;
        result.validate()?;
        Ok(result)
    }
}

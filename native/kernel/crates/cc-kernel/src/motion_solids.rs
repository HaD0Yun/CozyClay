//! The shapes of Studio records for motion sight lines. Build them once for the
//! query, then test every camera and joint directly against the placed shapes.
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_measure::page_solid;
use cc_motion::v3::edit_lanes::Body;
use cc_motion::v3::edit_vals::{get, truthy};
use cc_motion::v3::sightline::Solid;

struct RecordSolid(page_solid::Solid);

impl Solid for RecordSolid {
	fn hits(&self, b: &Body, eye: [f64; 3], p: [f64; 3]) -> bool {
		// Placed::of reads missing rows and half sizes as NaN.
		let r = if b.has_r { b.r } else { [[f64::NAN; 3]; 3] };
		let half = if b.has_half { b.half } else { [f64::NAN; 3] };
		self.0.hits(&page_solid::Placed::new(b.pos, r, half), eye, p)
	}
}

pub(crate) struct RecordSolids(Vec<(String, RecordSolid)>);

impl RecordSolids {
	pub fn of(records: &[Value]) -> KernelResult<Self> {
		let mut out = Vec::new();
		for record in records {
			if !matches!(record, Value::Obj(_)) || truthy(get(record, "hidden")) {
				continue;
			}
			let solid = page_solid::Solid::of(record).map_err(|e| KernelError::new(ErrorCode::InvalidArgument, e).at_path("$.params.records"))?;
			if let Some(solid) = solid {
				let id = match get(record, "id") {
					Value::Str(s) => s.clone(),
					other => other.to_json(),
				};
				out.push((id, RecordSolid(solid)));
			}
		}
		Ok(Self(out))
	}

	pub fn list(&self) -> Vec<(String, &dyn Solid)> {
		self.0.iter().map(|(id, s)| (id.clone(), s as &dyn Solid)).collect()
	}
}

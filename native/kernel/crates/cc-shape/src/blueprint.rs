//! The picture half of `src/sculpt-blueprint.js`: a generated model sheet (RGBA) cut into its views by the layout's
//! fractions (`cropBlueprintPanel`), each view masked by `referenceMask` and dropped with a notice when the mask fails
//! or the subject touches the panel edge (`cropBlueprintViews`). The prompt and the request stay with the page.

use crate::compare::{reference_mask, Image, Picture};
use crate::recipe_read::js_round;

/// One panel of `BLUEPRINT_LAYOUT`: `{ view, label, x, y, width, height }` (fractions of the sheet).
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
	pub view: String,
	pub label: String,
	pub x: f64,
	pub y: f64,
	pub width: f64,
	pub height: f64,
}

/// A kept view: `{ view, label, yaw, image, mask: { source, box } }` (box as fractions of the panel).
#[derive(Clone, Debug, PartialEq)]
pub struct BlueprintView {
	pub view: String,
	pub label: String,
	pub yaw: Option<f64>,
	pub image: Image,
	pub source: &'static str,
	pub bbox: [f64; 4],
}

/// `BLUEPRINT_VIEW_YAWS`: the camera yaw each compared view was drawn from; the top view has none.
pub fn blueprint_view_yaw(view: &str) -> Option<f64> {
	match view {
		"front" => Some(0.0),
		"side" => Some(90.0),
		"back" => Some(180.0),
		_ => None,
	}
}

/// `cropBlueprintPanel(image, panel)`: the panel cut on whole pixels. A panel of no pixels is refused (the JS's
/// typed array of a negative length throws); rows past the sheet stay zero, as the JS's short `subarray` leaves them.
pub fn crop_blueprint_panel(image: &Picture, panel: &Panel) -> Result<Image, String> {
	let (iw, ih) = (image.width as f64, image.height as f64);
	let left = js_round(panel.x * iw);
	let top = js_round(panel.y * ih);
	let w = js_round((panel.x + panel.width) * iw) - left;
	let h = js_round((panel.y + panel.height) * ih) - top;
	if !(w >= 0.0 && h >= 0.0) || !w.is_finite() || !h.is_finite() {
		return Err(format!("Invalid typed array length: {}", w * h * 4.0));
	}
	let (w, h) = (w as usize, h as usize);
	let mut data = vec![0u8; w * h * 4];
	for row in 0..h {
		let start = ((top + row as f64) * iw + left) * 4.0;
		if start < 0.0 {
			continue;
		}
		let start = start as usize;
		let end = (start + w * 4).min(image.data.len());
		if start >= end {
			continue;
		}
		data[row * w * 4..row * w * 4 + (end - start)].copy_from_slice(&image.data[start..end]);
	}
	Ok(Image { width: w, height: h, data })
}

/// `cropBlueprintViews(sheet, layout)`: `(views, notices)`.
pub fn crop_blueprint_views(sheet: &Picture, layout: &[Panel]) -> Result<(Vec<BlueprintView>, Vec<String>), String> {
	let mut views = Vec::new();
	let mut notices = Vec::new();
	for panel in layout {
		let image = crop_blueprint_panel(sheet, panel)?;
		let masked = (|| {
			let m = reference_mask(&image.picture(), 40.0, 256)?;
			let (width, height) = (m.width, m.height);
			let (mut min_x, mut max_x, mut min_y, mut max_y) = (width as f64, -1.0, height as f64, -1.0);
			for (i, &on) in m.mask.iter().enumerate() {
				if on == 0 {
					continue;
				}
				let px = (i % width) as f64;
				let py = ((i - i % width) / width) as f64;
				min_x = f64::min(min_x, px);
				max_x = f64::max(max_x, px);
				min_y = f64::min(min_y, py);
				max_y = f64::max(max_y, py);
			}
			if min_x == 0.0 || min_y == 0.0 || max_x == width as f64 - 1.0 || max_y == height as f64 - 1.0 {
				return Err("the subject touches the panel edge".to_string());
			}
			let (wf, hf) = (width as f64, height as f64);
			Ok((m.source, [min_x / wf, min_y / hf, (max_x - min_x + 1.0) / wf, (max_y - min_y + 1.0) / hf]))
		})();
		match masked {
			Ok((source, bbox)) => views.push(BlueprintView { view: panel.view.clone(), label: panel.label.clone(), yaw: blueprint_view_yaw(&panel.view), image, source, bbox }),
			Err(message) => notices.push(format!("{} view dropped: {}.", panel.label, message.strip_suffix('.').unwrap_or(&message))),
		}
	}
	Ok((views, notices))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn panel(view: &str, x: f64, y: f64) -> Panel {
		Panel { view: view.into(), label: view.into(), x, y, width: 0.5, height: 0.5 }
	}

	/// A white sheet of `w` x `h` with a dark square in each quarter, inset by `inset` pixels.
	fn sheet(w: usize, h: usize, inset: usize) -> Vec<u8> {
		let mut data = vec![255u8; w * h * 4];
		for y in 0..h {
			for x in 0..w {
				let (qx, qy) = (x % (w / 2), y % (h / 2));
				if qx >= inset && qx < w / 2 - inset && qy >= inset && qy < h / 2 - inset {
					let i = (y * w + x) * 4;
					data[i..i + 3].copy_from_slice(&[30, 60, 90]);
				}
			}
		}
		data
	}

	#[test]
	fn a_panel_is_cut_on_whole_pixels() {
		let data: Vec<u8> = (0..4 * 2 * 4).map(|v| v as u8).collect();
		let picture = Picture { width: 4, height: 2, data: &data };
		let cut = crop_blueprint_panel(&picture, &Panel { view: "side".into(), label: "Side".into(), x: 0.5, y: 0.5, width: 0.5, height: 0.5 }).unwrap();
		assert_eq!((cut.width, cut.height), (2, 1));
		assert_eq!(cut.data, (24..32).collect::<Vec<u8>>());
	}

	#[test]
	fn views_are_masked_and_an_edge_subject_is_dropped() {
		let data = sheet(80, 40, 5);
		let picture = Picture { width: 80, height: 40, data: &data };
		let layout = [panel("front", 0.0, 0.0), panel("side", 0.5, 0.0), panel("back", 0.0, 0.5), panel("top", 0.5, 0.5)];
		let (views, notices) = crop_blueprint_views(&picture, &layout).unwrap();
		assert_eq!(views.len(), 4, "{notices:?}");
		assert_eq!(views[0].yaw, Some(0.0));
		assert_eq!(views[3].yaw, None);
		assert_eq!(views[1].source, "border-colour");
		assert_eq!(views[0].bbox, [0.125, 0.25, 0.75, 0.5]);
		let mut edge = vec![255u8; 40 * 20 * 4];
		for y in 5..15 {
			for x in 0..20 {
				let i = (y * 40 + x) * 4;
				edge[i..i + 3].copy_from_slice(&[30, 60, 90]);
			}
		}
		let whole = Panel { view: "front".into(), label: "Front".into(), x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
		let (views, notices) = crop_blueprint_views(&Picture { width: 40, height: 20, data: &edge }, &[whole]).unwrap();
		assert!(views.is_empty());
		assert_eq!(notices, vec!["Front view dropped: the subject touches the panel edge.".to_string()]);
	}
}

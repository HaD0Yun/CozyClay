//! `src/sculpt-views.js` (75 lines). Lane shapes-recipe.
//! Scoring a recipe against several reference views (front, side, back).

use crate::compare::{compare_sculpt_to_reference, Candidate, Comparison, Image};
use crate::recipe::patch_sculpt_recipe;
use crate::recipe_read::{js_rem, js_round, num, round_fixed, to_fixed};
use crate::Json;

/// `VIEW_WEIGHTS`.
pub fn view_weight(view: &str) -> f64 {
	match view {
		"front" => 0.6,
		"side" => 0.25,
		_ => 0.15,
	}
}
/// `VIEW_RATIO_TOLERANCE`.
pub const VIEW_RATIO_TOLERANCE: f64 = 0.35;

/// `viewOfYaw(yaw)`: front (|yaw| <= 45), back (|yaw| >= 135) or side.
pub fn view_of_yaw(yaw: f64) -> &'static str {
	let turn = (js_rem(js_rem(yaw, 360.0) + 540.0, 360.0) - 180.0).abs();
	if turn <= 45.0 {
		"front"
	} else if turn >= 135.0 {
		"back"
	} else {
		"side"
	}
}

/// One row of `viewWeights`: `{ weight, excluded? }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Weight {
	pub weight: f64,
	pub excluded: Option<String>,
}

/// What `viewWeights` reads of a view: `{ yaw, weight?, heightToWidth }`.
pub struct ViewShape {
	pub yaw: f64,
	pub weight: Option<f64>,
	pub height_to_width: f64,
}

/// `viewWeights(views)`.
pub fn view_weights(views: &[ViewShape]) -> Vec<Weight> {
	let mut fronts: Vec<(usize, f64)> = views.iter().enumerate().map(|(index, v)| (index, v.yaw.abs())).filter(|&(index, _)| view_of_yaw(views[index].yaw) == "front").collect();
	fronts.sort_by(|a, b| (a.1 - b.1).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let front = fronts.first().copied();
	let front_ratio = front.map(|(index, _)| views[index].height_to_width);
	views
		.iter()
		.enumerate()
		.map(|(index, view)| {
			let weight = view.weight.unwrap_or_else(|| view_weight(view_of_yaw(view.yaw)));
			let Some((front_index, _)) = front else { return Weight { weight, excluded: None } };
			let ratio = front_ratio.unwrap_or(f64::NAN);
			if index == front_index || !(ratio > 0.0) {
				return Weight { weight, excluded: None };
			}
			let difference = (view.height_to_width / ratio - 1.0).abs();
			if difference <= VIEW_RATIO_TOLERANCE {
				return Weight { weight, excluded: None };
			}
			Weight {
				weight: 0.0,
				excluded: Some(format!(
					"height:width {} differs from the front's {} by {}% (over {}%)",
					to_fixed(view.height_to_width, 2),
					to_fixed(ratio, 2),
					num(js_round(difference * 100.0)),
					num(VIEW_RATIO_TOLERANCE * 100.0)
				)),
			}
		})
		.collect()
}

fn round(v: f64) -> f64 {
	round_fixed(v, 3)
}

/// One reference view: `{ yaw, image, weight? }`.
pub struct View {
	pub yaw: f64,
	pub image: Image,
	pub weight: Option<f64>,
}

/// `scoreViews`: the blended result and the weights used.
fn score_views(recipe: &Json, views: &[View], elevation: f64, weights: Option<&[Weight]>) -> Result<(Json, Vec<Weight>), String> {
	let results: Vec<Comparison> = views.iter().map(|v| compare_sculpt_to_reference(recipe, &v.image.picture(), v.yaw, elevation)).collect::<Result<_, _>>()?;
	let used: Vec<Weight> = match weights {
		Some(w) => w.to_vec(),
		None => view_weights(
			&views
				.iter()
				.enumerate()
				.map(|(i, v)| ViewShape { yaw: v.yaw, weight: v.weight, height_to_width: 1.0 / results[i].report.path(&["widthToHeight", "reference"]).and_then(Json::as_f64).unwrap_or(f64::NAN) })
				.collect::<Vec<_>>(),
		),
	};
	let total = used.iter().fold(0.0, |sum, row| sum + row.weight);
	if !(total > 0.0) {
		return Err("No view carries any weight: every view was excluded or given weight 0.".into());
	}
	let primary = (0..used.len()).fold(0, |best, index| if used[index].weight > used[best].weight { index } else { best });
	let iou = results.iter().enumerate().fold(0.0, |sum, (index, r)| sum + r.iou() * used[index].weight) / total;
	let rows: Vec<Json> = results
		.iter()
		.enumerate()
		.map(|(index, r)| {
			let report = &r.report;
			let extra: Vec<Json> = report.get("extraByPart").and_then(Json::as_arr).unwrap_or(&[]).iter().take(3).cloned().collect();
			let mut row = Json::obj(vec![
				("view", Json::str(view_of_yaw(views[index].yaw))),
				("yaw", Json::Num(views[index].yaw)),
				("weight", Json::Num(round(used[index].weight / total))),
				("iou", report.get("iou").cloned().unwrap_or(Json::Null)),
				("widthToHeight", report.get("widthToHeight").cloned().unwrap_or(Json::Null)),
				("missingByBand", report.get("missingByBand").cloned().unwrap_or(Json::Null)),
				("extraByPart", Json::Arr(extra)),
			]);
			if let Some(excluded) = &used[index].excluded {
				row.set("excluded", Json::str(excluded.clone()));
			}
			row
		})
		.collect();
	let mut report = results[primary].report.clone();
	report.set("iou", Json::Num(round(iou)));
	report.set("views", Json::Arr(rows));
	Ok((Json::obj(vec![("report", report), ("sheet", results[primary].sheet.to_json())]), used))
}

/// `scoreSculptAgainstViews(recipe, views, { elevation, candidates })`: `{ result, ranked?, refused? }`.
pub fn score_sculpt_against_views(recipe: &Json, views: &[View], elevation: f64, candidates: Option<&[Candidate]>) -> Result<Json, String> {
	if views.is_empty() {
		return Err("views needs at least one { yaw, reference }.".into());
	}
	let (result, weights) = score_views(recipe, views, elevation, None)?;
	let Some(candidates) = candidates else { return Ok(Json::obj(vec![("result", result)])) };
	let mut ranked = vec![(Json::str("current"), result.clone())];
	let mut refused = Vec::new();
	for candidate in candidates {
		let patched = patch_sculpt_recipe(recipe, &candidate.edits);
		if patched.get("ok") != Some(&Json::Bool(true)) {
			refused.push(Json::obj(vec![("label", candidate.label.clone()), ("error", patched.get("error").cloned().unwrap_or(Json::Null))]));
		} else {
			ranked.push((candidate.label.clone(), score_views(patched.get("recipe").unwrap(), views, elevation, Some(&weights))?.0));
		}
	}
	let iou = |r: &Json| r.path(&["report", "iou"]).and_then(Json::as_f64).unwrap_or(f64::NAN);
	ranked.sort_by(|a, b| (iou(&b.1) - iou(&a.1)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	Ok(Json::obj(vec![
		("result", result),
		("ranked", Json::Arr(ranked.into_iter().map(|(label, r)| Json::obj(vec![("label", label), ("result", r)])).collect())),
		("refused", Json::Arr(refused)),
	]))
}

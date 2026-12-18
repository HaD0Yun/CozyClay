//! Port of `src/route-owner.js` (52 lines at 251d40bb), lane screen-handles: whose route the studio shows for a
//! selection (the selected record when it owns a path, else its nearest routed descendant, breadth-first, record
//! order breaking a tie; a descendant a character carries is skipped). The JS is the specification (PORT-screen.md).

use cc_doc::json::Value;

fn has_route(o: &Value) -> bool {
	!matches!(o.get("path"), None | Some(Value::Null) | Some(Value::Bool(false)))
}
fn id(o: &Value) -> Option<&str> {
	o.get("id").and_then(Value::as_str)
}

/// `routeOwnerFor(objects, selectedId)`: the index of the record whose route the selection stands for.
pub fn route_owner_for(objects: &[Value], selected_id: Option<&str>) -> Option<usize> {
	let selected_id = selected_id.filter(|s| !s.is_empty())?;
	let selected = objects.iter().position(|o| id(o) == Some(selected_id))?;
	if has_route(&objects[selected]) {
		return Some(selected);
	}
	let children_of = |parent: &str| -> Vec<usize> { objects.iter().enumerate().filter(|(_, o)| o.get("parent").and_then(Value::as_str) == Some(parent)).map(|(i, _)| i).collect() };
	let mut seen: Vec<String> = vec![selected_id.to_string()];
	let mut level = vec![selected];
	while !level.is_empty() {
		let mut next = Vec::new();
		let mut best: Option<usize> = None;
		for &node in &level {
			let Some(node_id) = id(&objects[node]) else { continue };
			for child in children_of(node_id) {
				let cid = id(&objects[child]).unwrap_or("").to_string();
				if seen.contains(&cid) {
					continue;
				}
				seen.push(cid);
				let attached = !matches!(objects[child].get("attach"), None | Some(Value::Null) | Some(Value::Bool(false)));
				if !attached && has_route(&objects[child]) && best.map_or(true, |b| child < b) {
					best = Some(child);
				}
				next.push(child);
			}
		}
		if best.is_some() {
			return best;
		}
		level = next;
	}
	None
}

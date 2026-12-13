//! The JSON protocol end to end: what works answers, what another lane still writes answers a NOT_BUILT error
//! value (never an empty success), and bad input never panics.

use cc_kernel::Kernel;

fn fixture(name: &str) -> String {
	std::fs::read_to_string(format!("{}/../../fixtures/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn open_answers_what_the_kernel_reads_and_what_it_does_not_measure() {
	let mut kernel = Kernel::new();
	let path = format!("{}/../../fixtures/06-human-carried.cclayproject", env!("CARGO_MANIFEST_DIR"));
	let request = format!(r#"{{"id":"a","method":"open","session":"s1","params":{{"path":{}}}}}"#, cc_doc::Value::str(path).to_json());
	assert_eq!(
		kernel.handle(&request),
		r#"{"id":"a","ok":true,"result":{"revision":1,"branch":"main","form":"box","counts":{"objects":2,"boxes":3,"people":1,"shots":1,"frames":360},"notMeasured":[{"what":"character","id":"char-rig","reason":"model x-bot-tpose: a rig character, carried; not measured; shot pictures, sheets and videos (cozykernel, on the GPU) draw its figure"}],"session":"s1"}}"#
	);
	assert_eq!(kernel.handle(r#"{"id":1,"method":"sessions"}"#), r#"{"id":1,"ok":true,"result":{"sessions":["s1"]}}"#);
	assert_eq!(kernel.handle(r#"{"id":2,"method":"inspect","session":"s1","params":{"topic":"unmeasured"}}"#), r#"{"id":2,"ok":true,"result":{"notMeasured":[{"what":"character","id":"char-rig","reason":"model x-bot-tpose: a rig character, carried; not measured; shot pictures, sheets and videos (cozykernel, on the GPU) draw its figure"}]}}"#);
}

#[test]
fn doc_gives_back_the_document_it_was_given() {
	let mut kernel = Kernel::new();
	for name in ["01-sit-walk", "06-human-carried", "07-empty"] {
		let text = fixture(name);
		let compact = cc_doc::json::parse(&text).unwrap().to_json();
		let opened = kernel.handle(&format!(r#"{{"method":"open","session":"d","params":{{"document":{compact}}}}}"#));
		assert!(opened.contains(r#""ok":true"#), "{opened}");
		assert_eq!(kernel.handle(r#"{"method":"doc","session":"d"}"#), format!(r#"{{"id":null,"ok":true,"result":{{"revision":1,"document":{compact}}}}}"#));
	}
}

#[test]
fn what_is_not_built_says_so_and_bad_requests_name_their_field() {
	let mut kernel = Kernel::new();
	kernel.handle(r#"{"method":"new","session":"n","params":{"form":"box"}}"#);
	for (request, code) in [
		(r#"{"method":"eval","session":"n","params":{"script":"a = box(1, 1, 1"}}"#, "SCRIPT"),
		(r#"{"method":"tx","session":"n","params":{"action":"undo"}}"#, "NOT_FOUND"),
		(r#"{"method":"tx","session":"n","params":{"action":"rollback","name":"zz"}}"#, "NOT_FOUND"),
		(r#"{"method":"tx","session":"n","params":{"action":"switch","name":"zz"}}"#, "NOT_FOUND"),
		(r#"{"method":"tx","session":"n","params":{"action":"fly"}}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"delta","session":"n","params":{"since":9}}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"patch","session":"n","params":{"ops":[{"op":"set","in":"objects","id":"nope","fields":{"x":1}}]}}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"patch","session":"n","params":{"ops":[{"op":"timeline","frameCount":2}]}}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"patch","session":"n","params":{"base":7,"ops":[]}}"#, "CONFLICT"),
		(r#"{"method":"render","session":"n","params":{"width":3}}"#, if cfg!(feature = "studio") { "INVALID_ARGUMENT" } else { "UNSUPPORTED" }),
		(r#"{"method":"eval","session":"n","params":{}}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"eval","session":"missing","params":{"script":""}}"#, "NOT_FOUND"),
		(r#"{"method":"fly","session":"n"}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"open","session":"x","params":{"text":"{}"}}"#, "INVALID_DOCUMENT"),
		(r#"{"session":"n"}"#, "INVALID_ARGUMENT"),
		("[", "INVALID_DOCUMENT"),
	] {
		let response = kernel.handle(request);
		assert!(response.contains(&format!(r#""ok":false,"error":{{"code":"{code}""#)), "{request} -> {response}");
	}
	assert_eq!(kernel.session("n").unwrap().revision(), 1, "no failed call moved the revision");
}

#[test]
fn what_the_measure_lane_still_builds_is_said_never_claimed() {
	// with the kernel's own measurement (not built in this lane's tree), an eval lands and its observation says the
	// facts were not measured; it never answers an empty list of facts as if nothing were found
	let mut kernel = Kernel::new();
	kernel.handle(r#"{"method":"new","session":"n","params":{"form":"box"}}"#);
	let answer = kernel.handle(r#"{"method":"eval","session":"n","params":{"script":"a = box(1, 1, 1)"}}"#);
	let v = cc_doc::json::parse(&answer).unwrap();
	let result = v.get("result").unwrap();
	let text = result.get("text").and_then(cc_doc::Value::as_str).unwrap();
	if text.contains("facts not measured") {
		assert!(result.get("standing").is_none() && result.get("gone").is_none(), "{answer}");
		assert!(!text.contains("still stand"), "{answer}");
	}
	assert!(text.starts_with("ok: +a | 1 thing (1 box), 0 people, 0 shots"), "{answer}");
	// a rest the measurement cannot give yet is NOT_BUILT at the person's line, never a mistake of the script
	let sit = kernel.handle(r#"{"method":"eval","session":"n","params":{"script":"b = box(1, 1, 1)\nana = person(sit, at=(0, 0))"}}"#);
	if sit.contains(r#""ok":false"#) {
		assert!(sit.contains(r#""code":"NOT_BUILT""#) && sit.contains(r#""line":2"#), "{sit}");
	}
	let response = kernel.handle(r#"{"method":"measure","session":"n"}"#);
	assert!(response.contains(r#""ok":true"#) || response.contains(r#""code":"NOT_BUILT""#), "measure -> {response}");
	// the plan is a picture the binary's GPU draws: a kernel without the pictures (these tests) refuses it
	let response = kernel.handle(r#"{"method":"render","session":"n","params":{"view":"plan","width":320,"height":180}}"#);
	assert!(response.contains(r#""code":"UNSUPPORTED""#), "render plan -> {response}");
}

#[cfg(not(feature = "studio"))]
#[test]
fn the_editing_core_refuses_studio_methods_without_changing_the_project() {
	let mut kernel = Kernel::new();
	kernel.handle(r#"{"method":"new","session":"s","params":{"form":"human"}}"#);
	let doc = r#"{"method":"doc","session":"s"}"#;
	let before = kernel.handle(doc);
	for method in ["motion", "motion.v3.compile", "answer", "pose", "render", "frames", "bricks.fill", "compile.open", "told.at"] {
		let response = kernel.handle(&format!(r#"{{"method":"{method}","session":"s"}}"#));
		assert!(response.contains(r#""code":"UNSUPPORTED""#), "{response}");
		assert_eq!(kernel.handle(doc), before);
	}
}

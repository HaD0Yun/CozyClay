//! The JSON protocol end to end on the skeleton: what works today answers, what a lane still writes answers a
//! NOT_BUILT error value, and bad input never panics.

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
		r#"{"id":"a","ok":true,"result":{"revision":1,"branch":"main","form":"box","counts":{"objects":2,"boxes":3,"people":1,"shots":1,"frames":360},"notMeasured":[{"what":"character","id":"char-rig","reason":"model x-bot-tpose: a rig character, carried; not measured, not drawn"}],"session":"s1"}}"#
	);
	assert_eq!(kernel.handle(r#"{"id":1,"method":"sessions"}"#), r#"{"id":1,"ok":true,"result":{"sessions":["s1"]}}"#);
	assert_eq!(kernel.handle(r#"{"id":2,"method":"inspect","session":"s1","params":{"topic":"unmeasured"}}"#), r#"{"id":2,"ok":true,"result":{"notMeasured":[{"what":"character","id":"char-rig","reason":"model x-bot-tpose: a rig character, carried; not measured, not drawn"}]}}"#);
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
		(r#"{"method":"eval","session":"n","params":{"script":"a = box(1, 1, 1)"}}"#, "NOT_BUILT"),
		(r#"{"method":"measure","session":"n"}"#, "NOT_BUILT"),
		(r#"{"method":"render","session":"n","params":{"view":"plan","width":320,"height":180}}"#, "NOT_BUILT"),
		(r#"{"method":"tx","session":"n","params":{"action":"checkpoint"}}"#, "NOT_BUILT"),
		(r#"{"method":"delta","session":"n","params":{"since":1}}"#, "NOT_BUILT"),
		(r#"{"method":"patch","session":"n","params":{"ops":[{"op":"timeline","frameCount":240}]}}"#, "NOT_BUILT"),
		(r#"{"method":"patch","session":"n","params":{"ops":[{"op":"timeline","frameCount":2}]}}"#, "INVALID_ARGUMENT"),
		(r#"{"method":"patch","session":"n","params":{"base":7,"ops":[]}}"#, "CONFLICT"),
		(r#"{"method":"render","session":"n","params":{"width":3}}"#, "INVALID_ARGUMENT"),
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

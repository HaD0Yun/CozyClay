//! Where the kernel's language is meant to answer otherwise than the JavaScript, and why (each is listed in the
//! lane's diff file): names a JS object inherits (`constructor`, `toString`, ...) are plain names here, not
//! hidden built-ins; nesting past what a model writes is an error value here, where a JS engine runs out of stack.

use cc_lang::{declare, Declarations};

fn run(script: &str) -> Result<String, (u32, String)> {
	declare(script, &Declarations::default()).map(|d| format!("{:?}", d.after.vars.iter().map(|(n, v)| (n.clone(), v.to_json())).collect::<Vec<_>>())).map_err(|e| (e.line.unwrap_or(0), e.message))
}

#[test]
fn names_a_js_object_inherits_are_plain_names() {
	// JS: a fn object; here: an unknown name (a word)
	assert_eq!(run("v = constructor").unwrap(), r#"[("v", "{\"kind\":\"word\",\"word\":\"constructor\"}")]"#);
	// JS: [1] (Object(1)); here: not a function
	assert!(run("v = constructor(1)").unwrap_err().1.starts_with("constructor is no function here"));
	// JS: refused as a built-in name; here: a thing like any other name
	assert!(run("toString = box(1, 1, 1)").is_ok());
	// JS: the Object function; here: a thing has no such field
	assert!(run("a = box(1, 1, 1)\nv = a.constructor").unwrap_err().1.starts_with("a thing has x, y, z"));
}

#[test]
fn nesting_past_what_a_model_writes_is_an_error_value_not_a_crash() {
	let deep = format!("v = {}1{}", "(".repeat(5000), ")".repeat(5000));
	assert_eq!(run(&deep).unwrap_err().0, 1);
	let lists = format!("v = {}1{}", "[".repeat(70), "]".repeat(70));
	assert!(run(&lists).is_ok(), "70 nested lists still read");
}

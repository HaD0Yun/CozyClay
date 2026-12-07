use cc_doc::probe::SceneProbe;
use cc_doc::{Document, KernelError, KernelResult};
use crate::{EvalOptions, EvalOutcome};
pub fn eval(_doc: &mut Document, _source: &str, _options: EvalOptions, _probe: &dyn SceneProbe) -> KernelResult<EvalOutcome> { Err(KernelError::not_built("eval")) }

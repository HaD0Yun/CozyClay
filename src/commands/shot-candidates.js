// shot.frame with candidates: several framings in one call, each measured as frame_shot measures one (size on
// screen, clipped, occluded and by what, behind the camera), nothing written for them; then the one the call names is
// framed as an ordinary shot.frame, or none. The rows are the receipt's checks.candidates, whatever its status (a call
// that frames none changes nothing and still answers them).
import { STUDIO_TOOL_SCHEMAS } from '../studio-agent-protocol.js';
import { normalizeFramingArgs } from '../studio-framing-words.js';
import { StudioProtocolError } from '../studio-agent-protocol.js';

const MAX = 8;
const props = STUDIO_TOOL_SCHEMAS.frame_shot.properties;
export const CANDIDATE_PROPERTIES = {
  candidates: { type: 'array', minItems: 2, maxItems: MAX, items: props.framing, description: `2-${MAX} framings (as framing) measured in one call; checks.candidates answers per candidate n (1-based) derivedSize, screenFraction, clipped, occluded with occludedBy, behindCamera, or refused` },
  install: { oneOf: [{ type: 'integer', minimum: 1, maximum: MAX }, { type: 'string', enum: ['clear', 'none'] }], description: 'which candidate is framed: its n, clear (the first neither clipped, occluded nor behind the camera) or none; default none' },
};
const { framing: _framing, ...rest } = props;
// candidates is not among `required`: a call with neither framing nor candidates would be refused for the missing
// candidates (a union's refusal is its variant with the longest failing path), where it was refused for the missing
// framing. Such a call passes this variant and framedOrCandidates refuses it with the words it had.
export const CANDIDATE_INPUT = { type: 'object', properties: { ...rest, ...CANDIDATE_PROPERTIES }, required: ['subjectIds'], additionalProperties: false };

/** shot.frame args with each candidate's intent words in their declared spelling, as a single framing's are read. */
export function normalizeCandidateArgs(args) {
  const next = normalizeFramingArgs(args);
  if (!Array.isArray(next?.candidates)) return next;
  return { ...next, candidates: next.candidates.map(framing => normalizeFramingArgs({ framing }).framing) };
}

const clear = row => !row.refused && !row.clipped && !row.occluded && !row.behindCamera;
// a refusal of the protocol (by its name: the planner may come from another module graph than this file)
const refusal = error => error instanceof StudioProtocolError || error?.name === 'StudioProtocolError';

/** One measured row per candidate; a framing the measure refuses is a row with its reason. */
function measured(args, measure) {
  const errors = [];
  const rows = args.candidates.map((framing, index) => {
    const { candidates: _c, install: _i, ...one } = args;
    try {
      const plan = measure({ ...one, framing });
      const { derivedSize, screenFraction, clipped, occluded, behindCamera } = plan.checks;
      const by = plan.warnings.filter(warning => warning.code === 'OCCLUDED' && warning.id).map(warning => warning.id);
      return { n: index + 1, derivedSize, screenFraction: Math.round(screenFraction * 1000) / 1000, clipped: Boolean(clipped), occluded: Boolean(occluded), ...(by.length ? { occludedBy: by } : {}), behindCamera: Boolean(behindCamera) };
    } catch (error) {
      if (!refusal(error)) throw error;
      errors.push(error);
      return { n: index + 1, refused: `${error.code}: ${error.message}`.slice(0, 160) };
    }
  });
  // what refuses every candidate is the call's own (a subject or a shot that is not there), refused as one framing is
  if (errors.length === rows.length) throw new StudioProtocolError(errors[0].code, errors[0].message, errors[0].details ?? {});
  return rows;
}

/** shot.frame's run: its candidates measured (and one framed), or its one framing. framed(args): the ordinary
 * shot.frame; measure(args): the same framing measured, nothing written. */
export function framedOrCandidates(args, { framed, measure }) {
  if (args.candidates === undefined && args.framing === undefined && args.preset === undefined) throw new StudioProtocolError('INVALID_ARGUMENT', '$.args: missing required field "framing".', { path: '$.args.framing', rule: 'missing' });
  if (args.candidates === undefined) return framed(args);
  const rows = measured(args, measure), asked = args.install ?? 'none';
  const pick = asked === 'clear' ? rows.find(clear)?.n ?? null : asked === 'none' ? null : asked;
  if (pick !== null && pick > rows.length) throw new StudioProtocolError('INVALID_ARGUMENT', `install ${pick}: there are ${rows.length} candidates.`, { path: '$.args.install' });
  if (pick !== null && rows[pick - 1].refused) throw new StudioProtocolError('INVALID_ARGUMENT', `install ${pick}: that candidate was refused (${rows[pick - 1].refused}).`, { path: '$.args.install' });
  const head = `Measured ${rows.length} candidates (checks.candidates).`;
  if (pick === null) return { affectedIds: [], summary: `${head} None framed${asked === 'clear' ? ': no candidate is clear' : ''}.`, checks: { candidates: rows } };
  const { candidates, install: _install, ...one } = args;
  const done = framed({ ...one, framing: candidates[pick - 1] });
  return { ...done, summary: `${head} ${done.summary.replace(/^Framed/, `Framed ${pick}:`)}`.slice(0, 240), checks: { ...done.checks, candidates: rows } };
}

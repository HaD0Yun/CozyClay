// Each domain owns immutable authored slices here. The facade composes sessions
// across stores; neither this store nor its callers restore native snapshots.
import { createHistory, pushHistory, undoHistory, redoHistory } from './history.js';
import { StudioProtocolError } from './studio-error-codes.js';
import { sameJson } from './same-json.js';
import { copyAuthoredIntent, deepFreeze } from './store/authored-intent.js';

const fail = (code, message) => { throw new StudioProtocolError(code, message); };

export function createDocumentStore({ owned = {}, dev = import.meta.env?.DEV ?? true, copyIntent = copyAuthoredIntent } = {}) {
  const freeze = value => dev ? deepFreeze(value) : value;
  // Every value a copy made is the store's own: a later write reuses it rather than copying it again.
  const kept = new WeakSet();
  const copy = value => freeze(copyIntent(value, new Set(), kept));
  let slices = copy(owned);
  let snapshot = freeze({ revision: 0, domainRevisions: Object.fromEntries(Object.keys(owned).map(domain => [domain, 0])), slices });
  // A domain snapshot stays reference-stable while another domain changes. React projections can therefore
  // subscribe to one domain without rerendering for unrelated edits.
  const domainSnapshots = new Map(Object.keys(owned).map(domain => [domain, freeze({
    revision: 0,
    domainRevisions: { [domain]: 0 },
    slices: { [domain]: slices[domain] },
  })]));
  let history = createHistory({ historyEntryId: null, snapshot: slices });
  let active = null, running = 0, deferred = null;
  const listeners = new Set();
  const domainListeners = new Map();
  const owns = domain => Object.hasOwn(slices, domain);
  function requireOwner(domain) {
    if (!owns(domain)) fail('CAPABILITY_MISSING', `No document slice is owned for ${domain}.`);
  }
  function publish(next) {
    const changed = Object.keys(slices).filter(domain => slices[domain] !== next[domain]);
    if (!changed.length) return;
    slices = freeze(next);
    if (deferred) {
      deferred.changed = true;
      return;
    }
    flush();
  }
  function flush() {
    const changed = Object.keys(snapshot.slices).filter(domain => snapshot.slices[domain] !== slices[domain]);
    deferred = null;
    if (!changed.length) return false;
    const domainRevisions = { ...snapshot.domainRevisions };
    for (const domain of changed) domainRevisions[domain]++;
    snapshot = freeze({ revision: snapshot.revision + 1, domainRevisions, slices });
    for (const domain of changed) domainSnapshots.set(domain, freeze({
      revision: snapshot.revision,
      domainRevisions: { [domain]: domainRevisions[domain] },
      slices: { [domain]: slices[domain] },
    }));
    for (const listener of listeners) listener();
    for (const domain of changed) for (const listener of domainListeners.get(domain) ?? []) listener();
    return true;
  }
  function beginAction(domain, { deferPublish = false } = {}) {
    requireOwner(domain);
    if (active) fail('TARGET_BUSY', 'A document transaction is already open.');
    const before = slices;
    if (deferPublish) deferred = { changed: false };
    const check = () => { if (active !== session) fail('STALE_TARGET', 'Document transaction is no longer current.'); };
    const session = {
      // Permission ends at the synchronous publication boundary, not when an
      // async preparation finishes. Jobs explicitly re-enter through commit.
      run(fn) { check(); running++; try { return fn(); } finally { running--; } },
      touch(domain) { check(); requireOwner(domain); },
      update(domain, update) { return session.run(() => write(domain, update)); },
      // A point inside the open transaction. rollback(mark)
      // restores it and the transaction stays open; rollback() restores where it began.
      mark() { check(); return slices; },
      rollback(mark = before) { check(); publish(mark); },
      cancel({ restore = true } = {}) {
        if (active !== session) return false;
        active = null;
        if (restore) publish(before);
        deferred = null;
        return true;
      },
      commit({ historySnapshots = [] } = {}) {
        check(); active = null;
        const changed = Object.keys(slices).some(key => slices[key] !== before[key]);
        if (!changed) {
          deferred = null;
          return { historyEntryId: null };
        }
        let historyEntryId = null, present = history.present.snapshot;
        const entries = deferred ? historySnapshots : [slices];
        for (const next of entries) {
          if (!next || next === present || !Object.keys(slices).some(key => present[key] !== next[key])) continue;
          historyEntryId = crypto.randomUUID();
          history = pushHistory(history, { historyEntryId, snapshot: next });
          present = next;
        }
        if (present !== slices) {
          historyEntryId = crypto.randomUUID();
          history = pushHistory(history, { historyEntryId, snapshot: slices });
        }
        flush();
        return { historyEntryId };
      },
    };
    active = session;
    return session;
  }
  function recordAction(domain, fn, nested = false) {
    if (nested && active) {
      active.touch(domain);
      const result = active.run(fn);
      return result?.then ? result.then(result => ({ result, historyEntryId: null })) : { result, historyEntryId: null };
    }
    const session = beginAction(domain);
    const done = result => ({ result, ...session.commit() });
    const failed = error => { session.cancel(); throw error; };
    try { const result = session.run(fn); return result?.then ? result.then(done, failed) : done(result); }
    catch (error) { return failed(error); }
  }
  function write(domain, update) {
    requireOwner(domain);
    if (dev && !running) throw new TypeError(`A store-owned ${domain} write requires a bus run.`);
    if (!active) return recordAction(domain, () => write(domain, update)).result;
    if (!running) fail('TARGET_BUSY', 'A document transaction owns this write.');
    const next = typeof update === 'function' ? update(slices[domain]) : update;
    if (next !== slices[domain]) publish({ ...slices, [domain]: copy(next) });
    return slices[domain];
  }
  // A new external source is the baseline for every hand edit. Rebase both
  // sides of the cursor atomically so Undo cannot resurrect a stale object.
  function rebase(domain, update) {
    requireOwner(domain);
    if (active) fail('TARGET_BUSY', 'Finish the current edit before refreshing its source.');
    // Unrelated domain edits retain the same slice reference in their snapshots. Rebase each distinct source once
    // so a long history does not repeatedly rebuild an unchanged domain.
    const rebased = new Map(), sharedEntries = new WeakSet();
    function transform(entry) {
      const before = entry.snapshot[domain], cached = rebased.has(before);
      let next = rebased.get(before);
      if (!cached) {
        const updated = update(before);
        next = updated === before ? before : copy(updated);
        rebased.set(before, next);
      }
      if (next === before) return entry;
      const transformed = { ...entry, snapshot: freeze({ ...entry.snapshot, [domain]: next }) };
      if (cached) sharedEntries.add(transformed);
      return transformed;
    }
    // A step that only touched what the new source took away has nothing left to undo. Cache hits still compare
    // their full snapshots so the duplicate transform has the same filtering semantics as an uncached one.
    const same = (a, b) => (a.snapshot[domain] !== b.snapshot[domain] || sharedEntries.has(a) || sharedEntries.has(b))
      && sameJson(a.snapshot, b.snapshot);
    const present = transform(history.present);
    const past = history.past.map(transform).filter((entry, i, rows) => !same(entry, rows[i + 1] ?? present));
    const future = history.future.map(transform).filter((entry, i, rows) => !same(entry, rows[i - 1] ?? present));
    history = { present, past, future };
    publish(history.present.snapshot);
  }
  // The oldest snapshot has no retained pre-image. Its id cannot promise Undo.
  const retainedEntries = () => [...(history.past.length ? [...history.past.slice(1), history.present] : []), ...history.future];
  function step(redo) {
    if (active) fail('TARGET_BUSY', 'Finish the document transaction before traversing history.');
    const entry = redo ? history.future[0] : history.present;
    const next = (redo ? redoHistory : undoHistory)(history);
    if (!next) return null;
    history = next; publish(history.present.snapshot);
    return entry;
  }
  return {
    owns, read: domain => { requireOwner(domain); return slices[domain]; }, write, beginAction, recordAction, rebase,
    dispose() { active?.cancel(); listeners.clear(); domainListeners.clear(); },
    undo: () => step(false), redo: () => step(true),
    canUndo: id => !active && history.past.length > 0 && (id === undefined || history.present.historyEntryId === id),
    canRedo: () => !active && history.future.length > 0,
    getSnapshot: domain => {
      if (domain === undefined || domain === null) return snapshot;
      requireOwner(domain);
      return domainSnapshots.get(domain);
    },
    subscribe(listener, domain) {
      if (domain === undefined || domain === null) {
        listeners.add(listener);
        return () => listeners.delete(listener);
      }
      requireOwner(domain);
      let scoped = domainListeners.get(domain);
      if (!scoped) domainListeners.set(domain, scoped = new Set());
      scoped.add(listener);
      return () => {
        scoped.delete(listener);
        if (!scoped.size) domainListeners.delete(domain);
      };
    },
    isRetained: id => Boolean(id && retainedEntries().some(entry => entry.historyEntryId === id)),
    history: () => freeze(history),
    depths: () => ({ past: history.past.length, future: history.future.length }),
  };
}

// Compatibility for object producers with token-based drags. There is no
// separate object history: every preview, cancellation and traversal uses the
// document store. Immutable producer arrays retain their reference contract.
export function createSceneHistoryStore(initialObjects, { onObjects, onCommit } = {}) {
  const store = createDocumentStore({ owned: { objects: initialObjects }, dev: false, copyIntent: value => value });
  const read = () => store.read('objects');
  store.subscribe(() => onObjects?.(read()));
  let active = null, sequence = 0;
  function close(commit, notify = true) {
    const current = active; active = null;
    if (commit) {
      current.session.commit();
      if (notify) onCommit?.(current.before, read());
    } else current.session.cancel();
  }
  function settle(notify = true) {
    if (!active) return;
    const cancel = active.cancel;
    close(true, notify); cancel?.();
  }
  return {
    get objects() { return read(); },
    present: () => store.history().present.snapshot.objects,
    applyAtomic(fn) {
      settle();
      const before = read();
      store.recordAction('objects', () => store.write('objects', fn));
      if (before !== read()) onCommit?.(before, read());
    },
    begin(owner, cancel) {
      settle();
      active = { token: ++sequence, owner, cancel, before: read(), session: store.beginAction('objects') };
      return active.token;
    },
    applyIn(token, fn) { if (active?.token === token) active.session.update('objects', fn); },
    end(token, { commit }) { if (active?.token !== token) return false; close(commit); return true; },
    settle,
    undo() { settle(false); return store.undo() ? read() : null; },
    redo() { settle(false); return store.redo() ? read() : null; },
    canUndo: store.canUndo, canRedo: store.canRedo, depths: store.depths,
  };
}

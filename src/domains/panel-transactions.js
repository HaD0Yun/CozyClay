import { useContext, useEffect, useRef } from "react";
import { AppContext } from "../app-context.js";

export function useCastTransaction() {
	const app = useContext(AppContext), owner = app.storeDomain('cast');
	return { run: owner.edit, begin: owner.beginGesture, commit: () => owner.finishGesture(), cancel: () => owner.finishGesture(true), characterId: owner.activeId };
}

export function useStageTransaction() {
  const app = useContext(AppContext), session = useRef(null);
  const run = (...args) => {
    const receipt = app.bus.run(...args);
    if (!receipt.ok) app.notify(receipt.message);
    return receipt;
  };
  function finish(cancel = false) {
    if (!session.current) return;
    const { txId } = session.current;
    session.current = null;
    return run(cancel ? 'run.cancel' : 'run.commit', { txId });
  }
  function begin(id) {
    if (session.current?.id !== id) finish();
    if (!session.current) {
      const receipt = run('run.begin', { id, args: {} });
      if (receipt.ok) session.current = { id, txId: receipt.txId };
    }
    return session.current?.txId;
  }
  useEffect(() => () => { if (session.current) app.bus.run('run.cancel', { txId: session.current.txId }); }, [app]);
  return { run, begin, commit: () => finish(), cancel: () => finish(true) };
}

import { createContext, useContext, useMemo } from "react";

export const AppContext = createContext(null);

// Resolve the current scene session when a panel submits an edit.
export function useBus() {
  const app = useContext(AppContext);
  return useMemo(() => ({ run: (...args) => app.bus.run(...args), subscribe: (...args) => app.bus.subscribe(...args) }), [app]);
}

import { useCallback, useEffect, useRef, useState } from "react";
import { backend, type Checks, type Snapshot, type Summary } from "./backend";

export type ServiceState =
  | { status: "loading" }
  | { status: "ready"; snapshot: Snapshot; checks: Checks; summary: Summary | null }
  | { status: "error"; message: string };

/**
 * The service's state, kept current: read once, then again whenever the
 * service says something changed. Reads that overlap are coalesced so a burst
 * of signals costs one round trip.
 */
export function useService() {
  const [state, setState] = useState<ServiceState>({ status: "loading" });
  const inFlight = useRef<Promise<void> | null>(null);
  const again = useRef(false);

  const refresh = useCallback((): Promise<void> => {
    if (inFlight.current) {
      again.current = true;
      return inFlight.current;
    }
    const run = async () => {
      do {
        again.current = false;
        try {
          const [snapshot, checks, summary] = await Promise.all([
            backend.snapshot(),
            backend.checks(),
            // A settings file that fails to read shouldn't hide the rest.
            backend.summary().catch(() => null),
          ]);
          setState({ status: "ready", snapshot, checks, summary });
        } catch (e) {
          setState({ status: "error", message: String(e) });
        }
      } while (again.current);
    };
    inFlight.current = run().finally(() => {
      inFlight.current = null;
    });
    return inFlight.current;
  }, []);

  useEffect(() => {
    void refresh();
    return backend.onChanged(() => void refresh());
  }, [refresh]);

  return { state, refresh };
}

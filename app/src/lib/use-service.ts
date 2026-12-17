import { useCallback, useEffect, useRef, useState } from "react";
import { backend, inApp, type Checks, type Edit, type Settings, type Snapshot, type Summary } from "./backend";

export type ServiceState =
  | { status: "loading" }
  | { status: "ready"; snapshot: Snapshot; checks: Checks; summary: Summary | null; settings: Settings | null }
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
          const [snapshot, checks, summary, settings] = await Promise.all([
            backend.snapshot(),
            backend.checks(),
            // A settings file that fails to read shouldn't hide the rest.
            backend.summary().catch(() => null),
            backend.settings().catch(() => null),
          ]);
          // Something changed while reading: skip this read so an older
          // value never flashes over a newer one, and read again.
          if (again.current) continue;
          setState({ status: "ready", snapshot, checks, summary, settings });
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

  /**
   * Makes one change. The new settings show at once; the service's
   * ConfigChanged signal then brings the rest (the Overview's summary) up to date.
   */
  const edit = useCallback(async (e: Edit): Promise<void> => {
    const settings = await backend.edit(e);
    if (inFlight.current) again.current = true;
    setState((s) => (s.status === "ready" ? { ...s, settings } : s));
    if (!inApp) void refresh();
  }, [refresh]);

  return { state, refresh, edit };
}

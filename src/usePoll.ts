import { useEffect, useRef } from "react";

/** Calls `fn` now and every `ms` while ATLAS's window is visible. A new call never starts while the
 *  last one is still waiting (8 Dec: polls used to pile up behind a long chat reply and made the app lag),
 *  and nothing runs while the window is minimised or hidden. */
export function usePoll(fn: () => unknown, ms: number, deps: unknown[] = []) {
  const f = useRef(fn);
  f.current = fn;
  useEffect(() => {
    let busy = false;
    let stopped = false;
    const tick = async () => {
      if (busy || stopped || document.hidden) return;
      busy = true;
      try { await f.current(); } catch { /* the caller shows its own errors */ } finally { busy = false; }
    };
    tick();
    const timer = setInterval(tick, ms);
    const onVisible = () => { if (!document.hidden) tick(); };
    document.addEventListener("visibilitychange", onVisible);
    return () => { stopped = true; clearInterval(timer); document.removeEventListener("visibilitychange", onVisible); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
}

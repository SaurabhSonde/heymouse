import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "@/components/icon";

/** A short message near the bottom of the window, gone after a moment. */
export function useToast(ms = 2400) {
  const [toast, setToast] = useState<{ text: string; key: number } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const say = useCallback(
    (text: string) => {
      window.clearTimeout(timer.current);
      setToast({ text, key: Date.now() });
      timer.current = window.setTimeout(() => setToast(null), ms);
    },
    [ms],
  );
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return { toast, say };
}

export function Toast({ toast }: { toast: { text: string; key: number } | null }) {
  return (
    <div role="status" aria-live="polite" className="contents">
      {toast && (
        <div
          key={toast.key}
          className="fixed bottom-7 left-1/2 z-40 flex h-10 animate-toast-in items-center gap-2 rounded-full bg-ink pr-4 pl-3 text-body font-medium whitespace-nowrap text-[rgb(var(--base))] shadow-[0_10px_30px_-10px_rgb(11_11_12/0.5)]"
        >
          <Icon name="check" className="text-acc" />
          {toast.text}
        </div>
      )}
    </div>
  );
}

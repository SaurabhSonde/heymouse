import { useState } from "react";
import { Icon } from "@/components/icon";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { backend, type Checks } from "@/lib/backend";

const STEPS = [
  "Turn the mouse on with the switch underneath.",
  "Plug in its Bolt or Unifying receiver, or pair it over Bluetooth.",
  "Press the Easy-Switch button until the light for this computer glows.",
];

type CheckState = "ok" | "idle" | "bad";

function CheckRow({ label, state, text }: { label: string; state: CheckState; text: string }) {
  return (
    <div className="flex min-h-11 items-center justify-between gap-3 border-t border-line/6 py-2 text-body first:border-t-0">
      <span>{label}</span>
      <Badge variant={state === "bad" ? "outline" : "secondary"}>
        {state === "ok" && <Icon name="check" />}
        {state === "bad" && <span className="size-1.5 rounded-full bg-acc" />}
        {text}
      </Badge>
    </div>
  );
}

/** Shown on the mouse screens while no mouse is connected. */
export function NoMouse({
  running,
  checks,
  onCheckAgain,
}: {
  running: boolean;
  checks: Checks | null;
  onCheckAgain: () => Promise<void>;
}) {
  const [looking, setLooking] = useState(false);
  const [btError, setBtError] = useState<string | null>(null);

  const checkAgain = async () => {
    setLooking(true);
    // Hold "Looking…" long enough to read, so a fast answer doesn't flicker.
    await Promise.all([onCheckAgain(), new Promise((r) => setTimeout(r, 700))]);
    setLooking(false);
  };

  const openBluetooth = async () => {
    setBtError(null);
    try {
      await backend.openBluetoothSettings();
    } catch (e) {
      setBtError(String(e));
    }
  };

  const receivers = checks?.receivers ?? [];

  return (
    <div className="grid min-h-full animate-screen-in grid-cols-[240px_minmax(0,400px)] content-center items-center justify-center gap-14 px-4 pt-1 pb-6">
      <div className="relative size-60 justify-self-center" aria-hidden="true">
        <span className="absolute top-1/2 left-1/2 size-[150px] -translate-1/2 rounded-full border border-ink/8" />
        <span className="absolute top-1/2 left-1/2 size-[236px] -translate-1/2 rounded-full border border-ink/8" />
        <span className="absolute top-1/2 left-1/2 -translate-1/2 animate-seek rounded-full border border-acc/50" />
        <span className="absolute top-1/2 left-1/2 flex size-22 -translate-1/2 items-center justify-center rounded-3xl bg-card text-sub shadow-pop">
          <Icon name="mouse" className="size-8 stroke-[1.4]" />
        </span>
      </div>

      <div>
        <h2 className="text-display font-semibold tracking-[-0.02em]">Looking for your mouse</h2>
        <p className="mt-2 text-ui text-sub">
          HeyMouse picks it up the moment it wakes. Most mice sleep after a few idle minutes, so a click is often all it
          takes.
        </p>

        <Card className="mt-5 gap-0 px-4 py-1">
          {STEPS.map((s, i) => (
            <div key={s} className="flex min-h-12 items-center gap-3 border-t border-line/6 py-2 text-body first:border-t-0">
              <span className="inline-flex size-6 flex-none items-center justify-center rounded-md bg-ink/6 font-mono text-[11px] font-semibold">
                {i + 1}
              </span>
              <span>{s}</span>
            </div>
          ))}
        </Card>

        <Card className="mt-3 gap-0 px-4 py-1">
          <CheckRow
            label="HeyMouse service"
            state={running ? "ok" : "bad"}
            text={running ? "Running" : "Not running"}
          />
          <CheckRow
            label="Permission to read the mouse"
            state={checks?.permission === false ? "bad" : checks?.permission ? "ok" : "idle"}
            text={checks?.permission === false ? "Needs setup" : checks?.permission ? "Granted" : "Nothing to read yet"}
          />
          <CheckRow
            label="Receivers plugged in"
            state={receivers.length > 0 ? "ok" : "idle"}
            text={receivers.length > 0 ? receivers.join(", ") : "None found"}
          />
        </Card>

        <div className="mt-5 flex flex-wrap gap-2">
          <Button onClick={() => void checkAgain()} disabled={looking}>
            <Icon name="reset" className="size-3.5" />
            {looking ? "Looking…" : "Check again"}
          </Button>
          <Button variant="outline" onClick={() => void openBluetooth()}>
            <Icon name="bt" className="size-3.5" />
            Open Bluetooth settings
          </Button>
        </div>
        {btError && <p className="mt-3 text-small text-sub">{btError}</p>}
      </div>
    </div>
  );
}

import { useEffect, useId, useRef, useState } from "react";
import { Check, Copy, Loader2 } from "lucide-react";
import { api } from "../lib/api";
import { engineInfo, engineName } from "../lib/engines";
import { useStore, useT } from "../lib/store";
import type { DictEntry } from "../lib/types";

/** The app icon: a speech bubble with a lightning bolt. Same as app-icon.svg. */
export function Logo({ size = 18 }: { size?: number }) {
  const id = "g" + useId().replace(/[^a-zA-Z0-9]/g, "");
  return (
    <svg width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#ff9a1f" />
          <stop offset="1" stopColor="#e8323c" />
        </linearGradient>
      </defs>
      <rect x="16" y="16" width="480" height="480" rx="112" fill={`url(#${id})`} />
      <path
        d="M140 124h232a44 44 0 0 1 44 44v136a44 44 0 0 1-44 44H250l-78 62v-62h-32a44 44 0 0 1-44-44V168a44 44 0 0 1 44-44z"
        fill="#fff"
      />
      <path d="M276 152 196 262h54l-18 78 84-114h-56z" fill={`url(#${id})`} />
    </svg>
  );
}

/** Dictionary variants for a single word: "noun — house, home, building". */
export function Dict({ entries }: { entries: DictEntry[] }) {
  if (!entries.length) return null;
  return (
    <div className="dict">
      {entries.map((d, i) => (
        <div key={i}>
          {d.pos && <span className="pos">{d.pos}</span>}
          {d.terms.join(", ")}
        </div>
      ))}
    </div>
  );
}

/**
 * Copies `text`; a check mark shows for a moment. A new `flash` value shows
 * it without a click (the text was copied another way: Ctrl+C, auto-copy).
 */
export function CopyButton({
  text,
  title,
  label,
  size = 16,
  flash,
}: {
  text: string;
  title: string;
  label?: string;
  size?: number;
  flash?: number;
}) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const show = () => {
    setCopied(true);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied(false), 1200);
  };
  useEffect(() => {
    if (flash) show();
  }, [flash]);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  return (
    <button
      className={"btn icon" + (label ? " labeled" : "") + (copied ? " on" : "")}
      title={title}
      disabled={!text}
      onClick={() => void api.copyText(text).then(show)}
    >
      {copied ? <Check size={size} /> : <Copy size={size} />}
      {label && <span>{label}</span>}
    </button>
  );
}

/** AI services past this long get a word that waiting is normal. */
const SLOW_MS = 10_000;

/** "0.4 s", "12 s", "1:05". */
export function useDuration() {
  const t = useT();
  const lang = useStore((s) => s.lang);
  return (ms: number) => {
    const sec = ms / 1000;
    if (sec >= 60) {
      const m = Math.floor(sec / 60);
      return `${m}:${String(Math.floor(sec % 60)).padStart(2, "0")}`;
    }
    const n = sec.toLocaleString(lang, {
      maximumFractionDigits: sec < 10 ? 1 : 0,
      minimumFractionDigits: sec < 10 ? 1 : 0,
    });
    return t("tr.seconds", { n });
  };
}

/** Milliseconds since `since`, redrawn ten times a second. */
function useSince(since: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const h = window.setInterval(() => setNow(Date.now()), 100);
    return () => window.clearInterval(h);
  }, []);
  return Math.max(0, now - since);
}

/** The clock alone: next to the service button while an old translation is still shown. */
export function Elapsed({ since }: { since: number }) {
  const duration = useDuration();
  const ms = useSince(since);
  return (
    <span className="elapsed">
      <Loader2 size={13} className="spin" />
      {duration(ms)}
    </span>
  );
}

/**
 * Where the translation will be: "Claude is translating… 3.4 s". An AI
 * service that takes a while adds that it may: the program is not stuck.
 */
export function Working({ engine, since }: { engine: string; since: number }) {
  const t = useT();
  const duration = useDuration();
  const ms = useSince(since);
  return (
    <div className="working">
      <div className="working-line">
        <Loader2 size={15} className="spin" />
        <span>{t("tr.working", { engine: engineName(engine) })}</span>
        <span className="working-time">{duration(ms)}</span>
      </div>
      {engineInfo(engine)?.ai && ms > SLOW_MS && <div className="working-hint">{t("tr.slowAi")}</div>}
    </div>
  );
}

/** A thin running stripe along the top edge while a translation is on its way. */
export function Progress() {
  return <div className="progress" aria-hidden="true" />;
}

import { useEffect, useState, type ReactNode } from "react";
import { AlertCircle } from "lucide-react";

export function ErrorMsg({ error }: { error: unknown }) {
  if (!error) return null;
  const text = Array.isArray(error) ? error.join(" ") : error instanceof Error ? error.message : String(error);
  return (
    <p role="alert" className="mb-3 flex items-start gap-2 rounded-md border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm font-medium text-destructive">
      <AlertCircle className="mt-0.5 size-4 shrink-0" aria-hidden />{text}
    </p>
  );
}

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="mb-4 grid max-w-md gap-1.5 text-sm font-medium"><span>{label}</span>{children}</label>;
}

export const PageTitle = ({ children, sub }: { children: ReactNode; sub?: ReactNode }) => (
  <div className="mb-6">
    <h1 className="text-2xl font-semibold tracking-tight">{children}</h1>
    {sub && <p className="mt-1 text-muted-foreground">{sub}</p>}
  </div>
);

export const SectionTitle = ({ children }: { children: ReactNode }) => (
  <h2 className="mb-3 mt-8 text-lg font-semibold tracking-tight">{children}</h2>
);

export const Empty = ({ children }: { children: ReactNode }) => (
  <p className="rounded-lg border border-dashed border-border p-6 text-center text-sm text-muted-foreground">{children}</p>
);

export const linkClass = "font-medium text-primary hover:underline";

// Loads once per `key`; shows nothing but the error or a loading line until the data is there.
export function useLoad<T>(load: () => Promise<T>, key: string): { data?: T; error?: unknown; reload(): void } {
  const [state, setState] = useState<{ data?: T; error?: unknown }>({});
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let live = true;
    setState({});
    load().then((data) => live && setState({ data }), (error) => live && setState({ error }));
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, tick]);
  return { ...state, reload: () => setTick((t) => t + 1) };
}

export function Loading({ error, ready }: { error?: unknown; ready: boolean }) {
  if (error) return <ErrorMsg error={error} />;
  return ready ? null : <p className="text-sm text-muted-foreground">Loading...</p>;
}

export function timeAgo(iso: string, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - new Date(iso).getTime()) / 1000));
  const units: [number, string][] = [[31536000, "year"], [2592000, "month"], [86400, "day"], [3600, "hour"], [60, "minute"]];
  for (const [n, name] of units) if (s >= n) { const v = Math.floor(s / n); return `${v} ${name}${v > 1 ? "s" : ""} ago`; }
  return "just now";
}

export function formatSize(bytes: number): string {
  return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KiB`;
}

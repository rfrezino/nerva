import { useEffect, useState } from "react";
import { api, type Limit } from "../api";
import { ErrorMsg, PageTitle } from "../ui";

const per = (s: number) => (s === 3600 ? "per hour" : s === 86400 ? "per day" : `per ${s} seconds`);

export function Limits() {
  const [limits, setLimits] = useState<Limit[]>();
  const [error, setError] = useState<unknown>();
  useEffect(() => { api.limits().then(setLimits, setError); }, []);
  return (
    <section>
      <PageTitle>Limits</PageTitle>
      <p className="mb-4 text-sm text-muted-foreground">
        This is an experimental registry. Every write and read is limited, and the list below is what the server enforces right now.
        A call over a rate limit is answered with status 429 and says when to try again; a call over a size is answered with 413.
      </p>
      <ErrorMsg error={error} />
      <table className="w-full text-sm">
        <thead><tr className="text-left text-muted-foreground"><th className="py-1 pr-4">Limit</th><th className="py-1 pr-4">Maximum</th><th className="py-1">Applies to</th></tr></thead>
        <tbody>
          {limits?.map((l) => (
            <tr key={l.name} className="border-t border-border">
              <td className="py-1 pr-4 font-mono">{l.name}</td>
              <td className="py-1 pr-4">{l.max.toLocaleString("en-US")}{l.per_seconds ? ` ${per(l.per_seconds)}` : ""}</td>
              <td className="py-1">{l.what}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

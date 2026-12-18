import { Search as SearchIcon } from "lucide-react";
import { useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { api } from "../api";
import { Button, Card, Input, KindBadge, KindIcon, kindEdge } from "../components/ui";
import { Empty, Loading, SectionTitle, useLoad } from "../ui";

export function Home() {
  const [term, setTerm] = useState("");
  const go = useNavigate();
  const { data: recent, error } = useLoad(() => api.recent(), "recent");
  const submit = (e: FormEvent) => { e.preventDefault(); if (term.trim()) go(`/search/${encodeURIComponent(term.trim().toLowerCase())}`); };
  return (
    <section>
      <div className="py-10 text-center">
        <h1 className="text-4xl font-semibold tracking-tight">Nerva registry</h1>
        <p className="mx-auto mt-3 max-w-lg text-muted-foreground">Find contracts, the packages that claim to satisfy them, and blueprints to start from.</p>
        <form onSubmit={submit} role="search" className="mx-auto mt-6 flex max-w-md gap-2">
          <label className="relative flex-1">
            <span className="sr-only">Search by owner or name</span>
            <SearchIcon className="pointer-events-none absolute left-3 top-2.5 size-4 text-muted-foreground" aria-hidden />
            <Input className="pl-9" value={term} onChange={(e) => setTerm(e.target.value)} placeholder="Search by owner or name" />
          </label>
          <Button type="submit">Search</Button>
        </form>
      </div>
      <SectionTitle>Recently published</SectionTitle>
      <Loading error={error} ready={Boolean(recent)} />
      {recent && (recent.length === 0 ? <Empty>Nothing has been published yet.</Empty> : (
        <ul className="grid gap-3 sm:grid-cols-2">
          {recent.map((r) => (
            <li key={`${r.kind}/${r.owner}/${r.name}/${r.version}`}>
              <Card className={`h-full p-4 transition-colors hover:border-primary/50 ${kindEdge(r.kind)}`}>
                <div className="flex items-center justify-between gap-2">
                  <KindIcon kind={r.kind} />
                  <Link to={`/${r.owner}/${r.kind}s/${r.name}`} className="mr-auto font-medium text-primary hover:underline">{r.owner}.{r.name}</Link>
                  <KindBadge kind={r.kind} />
                </div>
                <p className="mt-1 text-xs text-muted-foreground">{r.version}</p>
                {r.description && <p className="mt-2 line-clamp-2 text-sm text-muted-foreground">{r.description}</p>}
              </Card>
            </li>
          ))}
        </ul>
      ))}
    </section>
  );
}

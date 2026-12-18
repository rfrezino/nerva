import { Link, useParams } from "react-router-dom";
import { api } from "../api";
import { Card } from "../components/ui";
import { Empty, Loading, PageTitle, SectionTitle, linkClass, useLoad } from "../ui";

export function Search() {
  const { term = "" } = useParams();
  const { data, error } = useLoad(() => api.search(term), term);
  const list = (rows: { owner: string; name: string }[], kind: string, none: string) =>
    rows.length === 0 ? <Empty>{none}</Empty> : (
      <Card className="p-0"><ul className="divide-y divide-border">{rows.map((r) => (
        <li key={r.owner + r.name} className="px-5 py-3"><Link to={`/${r.owner}/${kind}/${r.name}`} className={linkClass}>{r.owner}.{r.name}</Link></li>
      ))}</ul></Card>
    );
  return (
    <section>
      <PageTitle>Results for "{term}"</PageTitle>
      <Loading error={error} ready={Boolean(data)} />
      {data && (
        <>
          <SectionTitle>Contracts</SectionTitle>
          {list(data.contracts, "contracts", "No contracts.")}
          <SectionTitle>Packages</SectionTitle>
          {list(data.packages, "packages", "No packages.")}
          {list(data.blueprints, "blueprints", "No blueprints.")}
        </>
      )}
    </section>
  );
}

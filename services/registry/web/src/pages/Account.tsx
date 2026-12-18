import { Link, useParams } from "react-router-dom";
import { api, type Kind } from "../api";
import { Badge, Card } from "../components/ui";
import { Empty, Loading, PageTitle, SectionTitle, linkClass, useLoad } from "../ui";

function Items({ handle, kind }: { handle: string; kind: Kind }) {
  const { data, error } = useLoad(() => api.items(handle, kind), `${handle}/${kind}`);
  return (
    <>
      <SectionTitle>{{ contract: "Contracts", package: "Packages", blueprint: "Blueprints" }[kind]}</SectionTitle>
      <Loading error={error} ready={Boolean(data)} />
      {data && (data.length === 0 ? <Empty>None yet.</Empty> : (
        <Card className="p-0"><ul className="divide-y divide-border">{data.map((i) => (
          <li key={i.name} className="flex items-center justify-between px-5 py-3">
            <Link to={`/${handle}/${kind}s/${i.name}`} className={linkClass}>{i.name}</Link>
            <span className="text-sm text-muted-foreground">
              {i.implementations !== undefined && <>{i.implementations} {i.implementations === 1 ? "implementation" : "implementations"}, </>}latest {i.latest ?? "none"} ({i.versions} versions)
            </span>
          </li>
        ))}</ul></Card>
      ))}
    </>
  );
}

export function Account() {
  const { handle = "" } = useParams();
  const { data, error } = useLoad(() => api.account(handle), handle);
  return (
    <section>
      <Loading error={error} ready={Boolean(data)} />
      {data && (
        <PageTitle sub={<>{data.kind === "organization" ? "Organization" : "Person"} <code>{data.handle}</code></>}>
          {data.name}{data.verified && <> <Badge tone="primary">verified</Badge></>}
        </PageTitle>
      )}
      {data && <><Items handle={handle} kind="contract" /><Items handle={handle} kind="package" /><Items handle={handle} kind="blueprint" /></>}
    </section>
  );
}

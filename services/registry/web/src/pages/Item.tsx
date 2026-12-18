import { ExternalLink } from "lucide-react";
import { useState } from "react";
import Markdown from "react-markdown";
import { Link, useNavigate, useParams } from "react-router-dom";
import { api, type ItemDetail, type Kind, type VersionDetail } from "../api";
import { useAuth } from "../auth";
import { Badge, Button, Card, KindBadge, KindIcon, Select, cn } from "../components/ui";
import { Empty, ErrorMsg, Loading, formatSize, linkClass, timeAgo, useLoad } from "../ui";

// The page is a resource path: /<owner>/<kind>s/<name>[/versions[/<version>]][/<section>[/<file path>]]
// (`versions` alone is the list of versions; a section without a version is about the latest one).

function Code({ v, root, file }: { v: VersionDetail; root: string; file: string }) {
  const paths = v.files.map((f) => f.path);
  const open = v.files.find((f) => f.path === file) ?? (file ? undefined : v.files[0]);
  const lines = open ? open.content.split("\n") : [];
  const [copied, setCopied] = useState(false);
  const copy = () => { void navigator.clipboard?.writeText(open?.content ?? "").then(() => { setCopied(true); setTimeout(() => setCopied(false), 1500); }); };
  // files grouped under their folder, folders and files in path order
  const sorted = [...paths].sort((a, b) => a.localeCompare(b));
  let dir = "";
  return (
    <div className="grid md:grid-cols-[14rem_1fr]">
      <nav aria-label="Files" className="border-b border-border p-2 text-sm md:border-b-0 md:border-r">
        {sorted.map((p) => {
          const d = p.includes("/") ? p.slice(0, p.lastIndexOf("/")) : "";
          const header = d !== dir ? <p className="mt-2 px-2 py-1 font-mono text-xs text-muted-foreground">{d || "/"}</p> : null;
          dir = d;
          return (
            <div key={p}>{header}
              <Link to={`${root}/${p}`} aria-current={p === open?.path ? "page" : undefined}
                className={cn("block truncate rounded px-2 py-1 font-mono text-xs hover:bg-muted", d && "ml-3", p === open?.path ? "bg-muted font-semibold text-primary" : "text-foreground")}>{p.slice(d ? d.length + 1 : 0)}</Link>
            </div>
          );
        })}
      </nav>
      <div className="min-w-0">
        {!open ? <p role="alert" className="p-4 text-sm">No file {file} in this version.</p> : (
          <>
            <div className="flex items-center justify-between gap-3 border-b border-border px-4 py-2 text-xs text-muted-foreground">
              <code className="truncate text-foreground">{open.path}</code>
              <span className="flex shrink-0 items-center gap-3">{lines.length} lines · {formatSize(new Blob([open.content]).size)}
                <Button variant="outline" size="sm" onClick={copy}>{copied ? "Copied" : "Copy"}</Button></span>
            </div>
            <div className="flex max-h-[36rem] overflow-auto bg-muted font-mono text-xs leading-relaxed">
              <pre aria-hidden className="select-none border-r border-border px-3 py-4 text-right text-muted-foreground">{lines.map((_, i) => i + 1).join("\n")}</pre>
              <pre aria-label="file contents" className="flex-1 p-4">{open.content}</pre>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function Contracts({ v, item, kind }: { v: VersionDetail; item: ItemDetail; kind: Kind }) {
  if (kind === "contract") {
    const by = item.satisfied_by ?? [];
    return by.length === 0 ? <Empty>No package claims to satisfy this contract yet.</Empty> : (
      <Card className="p-0"><ul className="divide-y divide-border">{by.map((s) => (
        <li key={s.owner + s.name + s.version} className="flex items-center justify-between px-5 py-3">
          <Link to={`/${s.owner}/packages/${s.name}`} className={linkClass}>{s.owner}.{s.name}@{s.version}</Link>
          <span className="text-sm text-muted-foreground">for contract {s.contract_version} <Badge tone="warning">{s.status}</Badge></span>
        </li>
      ))}</ul></Card>
    );
  }
  const list = v.satisfies ?? [];
  return list.length === 0 ? <Empty>This version claims no contracts.</Empty> : (
    <Card className="p-0"><ul className="divide-y divide-border">{list.map((s) => {
      const owner = s.ref.split(".")[0] ?? "";
      const cname = s.ref.slice(owner.length + 1).split("@")[0];
      return <li key={s.ref} className="flex items-center justify-between px-5 py-3"><Link to={`/${owner}/contracts/${cname}`} className={linkClass}>{s.ref}</Link><Badge tone="warning">{s.status}, not verified</Badge></li>;
    })}</ul></Card>
  );
}

function refLink(ref: string) {
  const [on, v] = ref.split("@");
  const owner = on.split(".")[0] ?? "";
  return <Link to={`/${owner}/packages/${on.slice(owner.length + 1)}`} className={linkClass}>{on}@{v}</Link>;
}

function Dependencies({ v }: { v: VersionDetail }) {
  const list = v.dependencies ?? [];
  return list.length === 0 ? <Empty>This version has no dependencies.</Empty> : (
    <Card className="p-0"><ul className="divide-y divide-border">{list.map((d) => <li key={d} className="px-5 py-3">{refLink(d)}</li>)}</ul></Card>
  );
}

function Dependents({ item }: { item: ItemDetail }) {
  const list = item.dependents ?? [];
  return list.length === 0 ? <Empty>No package depends on this one yet.</Empty> : (
    <Card className="p-0"><ul className="divide-y divide-border">{list.map((d) => (
      <li key={d.owner + d.name} className="px-5 py-3"><Link to={`/${d.owner}/packages/${d.name}`} className={linkClass}>{d.owner}.{d.name}</Link></li>
    ))}</ul></Card>
  );
}

function Sidebar({ v, handle, item, kind }: { v: VersionDetail; handle: string; item: ItemDetail; kind: Kind }) {
  const row = (k: string, val: React.ReactNode) => <div><dt className="text-xs text-muted-foreground">{k}</dt><dd className="text-sm">{val}</dd></div>;
  const ext = (href?: string) => href && <a href={href} rel="noopener noreferrer nofollow" className={cn(linkClass, "inline-flex items-center gap-1")}>{href.replace(/^https?:\/\//, "")}<ExternalLink className="size-3" aria-hidden /></a>;
  return (
    <aside aria-label="Metadata" className="grid content-start gap-4">
      <Card className="grid gap-3 p-4">
        <h2 className="font-semibold">Metadata</h2>
        <dl className="grid gap-3">
          {row("Published", timeAgo(v.created_at))}
          {v.meta.license && row("License", v.meta.license)}
          {row("Size", formatSize(v.size_bytes))}
          {row("Downloads", `${item.downloads} total, ${v.downloads} for this version`)}
          {row("Owner", <Link to={`/${handle}`} className={linkClass}>{handle}</Link>)}
          {v.meta.repository && row("Repository", ext(v.meta.repository))}
          {v.meta.homepage && row("Homepage", ext(v.meta.homepage))}
        </dl>
      </Card>
      {kind === "blueprint" && (
        <Card className="p-4">
          <h2 className="mb-1 font-semibold">Start a project</h2>
          <pre aria-label="install snippet" className="mt-2 overflow-auto rounded bg-muted p-2 font-mono text-xs">{`nerva new my-app --from ${v.owner}.${v.name}`}</pre>
          <p className="mt-2 text-xs text-muted-foreground">Writing a blueprint? <code>nerva blueprint prompt .</code> prints a prompt for ARCHITECTURE.md</p>
        </Card>
      )}
      {kind === "package" && (
        <Card className="p-4">
          <h2 className="mb-1 font-semibold">Install</h2>
          <p className="text-xs text-muted-foreground">Add to your nerva.toml, then run <code>nerva fetch .</code></p>
          <pre aria-label="install snippet" className="mt-2 overflow-auto rounded bg-muted p-2 font-mono text-xs">{`[dependencies]\n${v.name} = "${v.owner}.${v.name}@${v.version}"`}</pre>
        </Card>
      )}
      <Card className="p-4">
        <h2 className="mb-1 font-semibold">Checksum</h2>
        <p className="text-xs text-muted-foreground">SHA-256 of the source files</p>
        <code className="mt-2 block break-all font-mono text-xs">{v.source_sha256}</code>
      </Card>
    </aside>
  );
}

type Json = any; // BLUEPRINT.json is untrusted and optional-shaped: every access below is guarded
const list = (x: Json): Json[] => (Array.isArray(x) ? x : []);
const str = (x: Json) => (typeof x === "string" || typeof x === "number" ? String(x) : "");

function Parts({ v }: { v: VersionDetail }) {
  const file = v.files.find((f) => f.path === "BLUEPRINT.json");
  if (!file) return <Empty>This version has no BLUEPRINT.json.</Empty>;
  let m: Json;
  try { m = JSON.parse(file.content); if (!m || typeof m !== "object") throw new Error("not an object"); } catch {
    return <Card><pre aria-label="BLUEPRINT.json" className="overflow-auto p-4 font-mono text-xs">{file.content}</pre></Card>;
  }
  const h = (t: string) => <h3 className="mb-2 mt-6 font-semibold first:mt-0">{t}</h3>;
  const cell = "px-3 py-2 text-left align-top";
  return (
    <Card className="p-4">
      {h("Parts")}
      {list(m.parts).length === 0 ? <p className="text-sm text-muted-foreground">No parts.</p> : (
        <table aria-label="parts" className="w-full text-sm"><thead><tr><th className={cell}>Ref</th><th className={cell}>Version</th><th className={cell}>Kind</th><th className={cell}>Registry</th></tr></thead>
          <tbody>{list(m.parts).map((p, i) => <tr key={i} className="border-t border-border"><td className={cell}>{str(p?.ref)}</td><td className={cell}>{str(p?.version)}</td><td className={cell}>{str(p?.kind)}</td><td className={cell}>{str(p?.registry)}</td></tr>)}</tbody></table>
      )}
      {h("Slots")}
      {list(m.slots).length === 0 ? <p className="text-sm text-muted-foreground">No slots.</p> : (
        <ul aria-label="slots" className="space-y-3">{list(m.slots).map((s, i) => (
          <li key={i} className="text-sm">
            <span className="font-medium">{str(s?.kind) === "usecase" ? str(s?.class) : `${str(s?.contract)} (${str(s?.class)})`}</span> <Badge>{str(s?.kind) || "slot"}</Badge> <code className="text-xs text-muted-foreground">{str(s?.file)}</code>
            <ul className="ml-4 mt-1 font-mono text-xs">{list(s?.operations).map((o, j) => <li key={j}>{str(o?.signature) || str(o?.name)}</li>)}</ul>
          </li>
        ))}</ul>
      )}
      {list(m.settings).length > 0 && <>{h("Settings")}<ul aria-label="settings" className="text-sm">{list(m.settings).map((s, i) => <li key={i}><code>{str(s?.name)}</code>{s?.default !== undefined && <span className="text-muted-foreground"> default {str(s.default)}</span>}</li>)}</ul></>}
      {list(m.features).length > 0 && <>{h("Features")}<ul aria-label="features" className="text-sm">{list(m.features).map((f, i) => <li key={i}><code>{str(f?.name)}</code> {str(f?.description)}{f?.default !== undefined && <span className="text-muted-foreground"> default {str(f.default)}</span>}</li>)}</ul></>}
      {list(m.plugin_points).length > 0 && <>{h("Plugin points")}<ul aria-label="plugin points" className="text-sm">{list(m.plugin_points).map((f, i) => <li key={i}><code>{str(f?.name)}</code> {str(f?.contract)} {str(f?.description)}</li>)}</ul></>}
      {list(m.read_first).length > 0 && <>{h("Read first")}<ol aria-label="read first" className="list-decimal pl-5 text-sm">{list(m.read_first).map((p, i) => <li key={i}><code>{str(p)}</code></li>)}</ol></>}
    </Card>
  );
}

type Section = "architecture" | "parts" | "readme" | "code" | "versions" | "contracts" | "dependencies" | "dependents";

function Body({ handle, kind, version, v, item, section, file, base, root }: { handle: string; kind: Kind; version: string; v: VersionDetail; item: ItemDetail; section: Section; file: string; base: string; root: string }) {
  const bp = kind === "blueprint";
  const arch = v.files.find((f) => f.path === "ARCHITECTURE.md");
  const readme = v.files.find((f) => f.path === "README.md");
  const claims = kind === "contract" ? (item.satisfied_by ?? []).length : (v.satisfies ?? []).length;
  const tabs: [Section, string][] = [["readme", "Readme"], ["code", "Code"], ["versions", `${item.versions.length} Versions`], ["contracts", kind === "contract" ? `Satisfied by (${claims})` : `Contracts (${claims})`]];
  if (bp) tabs.unshift(["architecture", "Architecture"], ["parts", "Parts and Slots"]);
  if (kind === "package") tabs.push(["dependencies", `Dependencies (${(v.dependencies ?? []).length})`], ["dependents", `Dependents (${(item.dependents ?? []).length})`]);
  // the list of versions and the dependents belong to the item, the rest to the version being shown
  const href = (id: Section) => (id === "versions" || id === "dependents" ? `${base}/${id}` : `${root}/${id}`);
  return (
    <>
      <nav aria-label="Sections" className="mb-6 flex flex-wrap gap-1 border-b border-border">{tabs.map(([id, label]) => (
        <Link key={id} to={href(id)} aria-current={section === id ? "page" : undefined}
          className={cn("-mb-px border-b-2 px-4 py-2 text-sm", section === id ? "border-primary font-semibold text-primary" : "border-transparent text-muted-foreground hover:text-foreground")}>{label}</Link>
      ))}</nav>
      <div className="grid gap-6 lg:grid-cols-[1fr_16rem]">
        <div className="min-w-0">
          {section === "architecture" && (arch ? <Card><div className="readme"><Markdown>{arch.content}</Markdown></div></Card> : <Empty>This version has no ARCHITECTURE.md.</Empty>)}
          {section === "parts" && <Parts v={v} />}
          {section === "readme" && (readme ? <Card><div className="readme"><Markdown>{readme.content}</Markdown></div></Card> : <Empty>This version has no README.md.</Empty>)}
          {section === "code" && <Card className="p-0"><Code v={v} root={`${root}/code`} file={file} /></Card>}
          {section === "versions" && (
            <Card className="p-0"><ul className="divide-y divide-border">{item.version_info.map((i) => (
              <li key={i.version} className="flex items-center justify-between gap-3 px-5 py-3">
                <Link to={`${base}/versions/${i.version}`} className={cn("font-medium hover:underline", i.version === version && "text-primary", i.withdrawn && "line-through")}>{i.version}</Link>{i.withdrawn && <Badge tone="warning">withdrawn</Badge>}
                <span className="ml-auto text-sm text-muted-foreground">{timeAgo(i.created_at)} · {formatSize(i.size_bytes)} · {i.downloads} downloads{i.license ? ` · ${i.license}` : ""}</span>
              </li>
            ))}</ul></Card>
          )}
          {section === "contracts" && <Contracts v={v} item={item} kind={kind} />}
          {section === "dependencies" && <Dependencies v={v} />}
          {section === "dependents" && <Dependents item={item} />}
        </div>
        <Sidebar v={v} handle={handle} item={item} kind={kind} />
      </div>
    </>
  );
}

const SECTIONS: Section[] = ["architecture", "parts", "readme", "code", "versions", "contracts", "dependencies", "dependents"];

/** The page address read as a resource path: optional `versions/<version>`, then a section, then a file path. */
function parsePath(rest: string): { version: string; section?: Section; file: string; list: boolean } {
  const p = rest.split("/").filter(Boolean);
  if (p[0] === "versions" && p.length === 1) return { version: "", section: "versions", file: "", list: true };
  const version = p[0] === "versions" ? p[1] ?? "" : "";
  const tail = p.slice(version ? 2 : 0);
  const section = SECTIONS.find((x) => x === tail[0]);
  return { version, section, file: tail.slice(1).join("/"), list: false };
}

export function Item({ kind }: { kind: Kind }) {
  const { handle = "", name = "", "*": rest = "" } = useParams();
  const go = useNavigate();
  const url = parsePath(rest);
  const { me } = useAuth();
  const { data, error, reload } = useLoad(() => api.item(handle, kind, name), `${handle}/${kind}/${name}`);
  const version = url.version || data?.versions[0] || "";
  const section: Section = url.section ?? (kind === "blueprint" ? "architecture" : "readme");
  const base = `/${handle}/${kind}s/${name}`;
  const root = url.version ? `${base}/versions/${url.version}` : base;
  const { data: current, error: versionError, reload: reloadVersion } = useLoad(() => (version ? api.version(handle, kind, name, version) : Promise.resolve(undefined)), `${handle}/${kind}/${name}/${version}`);
  const canWithdraw = Boolean(me?.accounts.some((a) => a.handle === handle && (a.role === "owner" || a.role === "publisher")));
  const [problem, setProblem] = useState<unknown>();
  const toggleWithdraw = async () => {
    if (!current) return;
    try { await api.withdraw(handle, kind, name, version, !current.withdrawn); setProblem(undefined); reload(); reloadVersion(); } catch (err) { setProblem(err); }
  };
  return (
    <section>
      <Loading error={error} ready={Boolean(data)} />
      {data && (
        <>
          <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
            <div>
              <h1 className="flex items-center gap-3 text-2xl font-semibold tracking-tight"><KindIcon kind={kind} />{handle}.{name} <KindBadge kind={kind} /></h1>
              <p className="mt-1 text-muted-foreground">{current?.description || "No description."}</p>
              {current?.meta?.keywords && <p className="mt-3 flex flex-wrap gap-1.5">{current.meta.keywords.map((k) => <Badge key={k}>#{k}</Badge>)}</p>}
            </div>
            <label className="grid gap-1.5 text-sm font-medium"><span>Version</span>
              <Select className="w-36" value={version} onChange={(e) => go(`${base}/versions/${e.target.value}/${section === "versions" || section === "dependents" ? "readme" : section}`)}>{data.versions.map((v) => <option key={v}>{v}</option>)}</Select>
            </label>
          </div>
          {current?.withdrawn && <p role="status" className="mb-4 rounded-md border border-warning/40 bg-warning/10 px-3 py-2 text-sm">This version was withdrawn: it stays available to projects that already use it, but new projects should pick another version.</p>}
          {canWithdraw && current && <div className="mb-4"><Button variant="outline" size="sm" onClick={() => void toggleWithdraw()}>{current.withdrawn ? "Restore this version" : "Withdraw this version"}</Button><ErrorMsg error={problem} /></div>}
          <Loading error={versionError} ready={Boolean(current) || !version} />
          {current && <Body key={version} handle={handle} kind={kind} version={version} v={current} item={data} section={section} file={url.file} base={base} root={root} />}
        </>
      )}
    </section>
  );
}

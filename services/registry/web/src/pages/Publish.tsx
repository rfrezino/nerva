import { useState, type ChangeEvent, type FormEvent } from "react";
import { Link, Navigate } from "react-router-dom";
import { api, type Kind, type SourceFile } from "../api";
import { useAuth } from "../auth";
import { validatePublish } from "../publish";
import { Button, Card, Input, Select, Textarea } from "../components/ui";
import { ErrorMsg, Field, PageTitle, linkClass } from "../ui";

export function Publish() {
  const { me, loading } = useAuth();
  const [owner, setOwner] = useState("");
  const [kind, setKind] = useState<Kind>("contract");
  const [name, setName] = useState("");
  const [version, setVersion] = useState("");
  const [description, setDescription] = useState("");
  const [satisfies, setSatisfies] = useState("");
  const [license, setLicense] = useState("");
  const [repository, setRepository] = useState("");
  const [homepage, setHomepage] = useState("");
  const [keywords, setKeywords] = useState("");
  const [dependencies, setDependencies] = useState("");
  const [files, setFiles] = useState<SourceFile[]>([]);
  const [errors, setErrors] = useState<string[]>([]);
  const [done, setDone] = useState("");

  if (loading) return <p>Loading...</p>;
  if (!me) return <Navigate to="/login" />;
  const targets = me.accounts.filter((a) => a.role === "owner" || a.role === "publisher");
  const handle = owner || targets[0]?.handle || "";

  const pick = async (e: ChangeEvent<HTMLInputElement>) => {
    const list = Array.from(e.target.files ?? []);
    // webkitRelativePath keeps folders when a directory was chosen; plain files use their name.
    setFiles(await Promise.all(list.map(async (f) => ({ path: f.webkitRelativePath.split("/").slice(1).join("/") || f.name, content: await f.text() }))));
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setDone("");
    const refs = kind === "package" ? satisfies.split(/[\s,]+/).filter(Boolean) : [];
    const problems = validatePublish({ kind, name, version, files, satisfies: refs });
    if (!handle) problems.push("You have no account that may publish.");
    setErrors(problems);
    if (problems.length > 0) return;
    try {
      const deps = dependencies.split(/[\s,]+/).filter(Boolean);
      const kw = keywords.split(/[\s,]+/).filter(Boolean);
      await api.publish(handle, kind, name, {
        version, description, files,
        ...(license && { license }), ...(repository && { repository }), ...(homepage && { homepage }), ...(kw.length && { keywords: kw }),
        ...(kind === "package" ? { satisfies: refs, ...(deps.length && { dependencies: deps }) } : {}),
      });
      setDone(`Published ${handle}.${name}@${version}`);
    } catch (err) {
      setErrors([err instanceof Error ? err.message : String(err)]);
    }
  };

  return (
    <section>
      <PageTitle sub="Versions are immutable: a published version cannot be changed or deleted.">Publish a version</PageTitle>
      <Card><form onSubmit={submit}>
        <Field label="Account">
          <Select value={handle} onChange={(e) => setOwner(e.target.value)}>{targets.map((a) => <option key={a.handle}>{a.handle}</option>)}</Select>
        </Field>
        <Field label="Kind">
          <Select value={kind} onChange={(e) => setKind(e.target.value as Kind)}><option value="contract">contract</option><option value="package">package</option></Select>
        </Field>
        <Field label="Name"><Input value={name} onChange={(e) => setName(e.target.value)} /></Field>
        <Field label="Version"><Input value={version} onChange={(e) => setVersion(e.target.value)} placeholder="1.0" /></Field>
        <Field label="Description"><Textarea value={description} onChange={(e) => setDescription(e.target.value)} /></Field>
        <Field label="License (optional, e.g. MIT OR Apache-2.0)"><Input value={license} onChange={(e) => setLicense(e.target.value)} /></Field>
        <Field label="Repository URL (optional)"><Input value={repository} onChange={(e) => setRepository(e.target.value)} placeholder="https://" /></Field>
        <Field label="Homepage URL (optional)"><Input value={homepage} onChange={(e) => setHomepage(e.target.value)} placeholder="https://" /></Field>
        <Field label="Keywords (optional, up to 5, separated by spaces)"><Input value={keywords} onChange={(e) => setKeywords(e.target.value)} /></Field>
        {kind === "package" && (
          <>
            <Field label="Contracts it satisfies (owner.contract@version, separated by spaces)"><Input value={satisfies} onChange={(e) => setSatisfies(e.target.value)} /></Field>
            <Field label="Dependencies (owner.package@version, separated by spaces)"><Input value={dependencies} onChange={(e) => setDependencies(e.target.value)} /></Field>
          </>
        )}
        <Field label="Files (.nrv, nerva.toml, README.md)"><Input type="file" multiple className="h-auto py-1.5" onChange={(e) => void pick(e)} /></Field>
        <ul className="mb-4 font-mono text-xs text-muted-foreground">{files.map((f) => <li key={f.path}>{f.path}</li>)}</ul>
        <ErrorMsg error={errors.length ? errors : undefined} />
        <Button type="submit">Publish</Button>
      </form></Card>
      {done && <p role="status" className="mt-4 rounded-md border border-border bg-muted px-3 py-2 text-sm">{done}. <Link to={`/${handle}/${kind}s/${name}`} className={linkClass}>View it</Link></p>}
    </section>
  );
}

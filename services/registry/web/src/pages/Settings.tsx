import { useState, type FormEvent } from "react";
import { Link, Navigate } from "react-router-dom";
import { api, type NewToken, type Role } from "../api";
import { useAuth } from "../auth";
import { Badge, Button, Card, Input, Select } from "../components/ui";
import { ErrorMsg, Field, Loading, PageTitle, SectionTitle, linkClass, useLoad } from "../ui";

export function Tokens() {
  const { data, error, reload } = useLoad(() => api.listTokens(), "tokens");
  const [name, setName] = useState("");
  const [created, setCreated] = useState<NewToken | null>(null);
  const [problem, setProblem] = useState<unknown>();
  const create = async (e: FormEvent) => {
    e.preventDefault();
    try { setCreated(await api.createToken(name)); setName(""); setProblem(undefined); reload(); } catch (err) { setProblem(err); }
  };
  const revoke = async (id: number) => {
    try { await api.revokeToken(id); reload(); } catch (err) { setProblem(err); }
  };
  return (
    <Card className="mt-6">
      <h2 className="mb-3 text-lg font-semibold tracking-tight">API tokens</h2>
      <Loading error={error} ready={Boolean(data)} />
      <ul className="mb-4 divide-y divide-border">{data?.map((t) => <li key={t.id} className="flex items-center justify-between py-2">{t.name} <Button variant="destructive" size="sm" onClick={() => void revoke(t.id)} aria-label={`Revoke ${t.name} (${t.id})`}>Revoke</Button></li>)}</ul>
      <p className="mb-4 text-sm text-muted-foreground">Packages are published from the <code>nerva</code> command: create a key below, then <code>nerva login</code> (paste the key) and <code>nerva publish .</code>.</p>
      <form onSubmit={create}>
        <Field label="Token name"><Input value={name} onChange={(e) => setName(e.target.value)} required /></Field>
        <Button type="submit">Create token</Button>
      </form>
      <ErrorMsg error={problem} />
      {created && (
        <div role="status" className="mt-4 rounded-md border border-warning/40 bg-warning/10 p-4 text-sm">
          <p>Copy this token now. It is shown only once.</p>
          <code className="my-2 block break-all rounded bg-muted p-2 font-mono text-xs">{created.token}</code> <Button size="sm" onClick={() => setCreated(null)}>I have copied it</Button>
        </div>
      )}
    </Card>
  );
}

function Orgs({ onCreated }: { onCreated(): void }) {
  const [handle, setHandle] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState<unknown>();
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try { await api.createOrg(handle, name); setHandle(""); setName(""); setError(undefined); onCreated(); } catch (err) { setError(err); }
  };
  return (
    <Card className="mt-6"><form onSubmit={submit}>
      <h2 className="mb-3 text-lg font-semibold tracking-tight">Create an organization</h2>
      <Field label="Organization handle"><Input value={handle} onChange={(e) => setHandle(e.target.value)} required /></Field>
      <Field label="Organization name"><Input value={name} onChange={(e) => setName(e.target.value)} required /></Field>
      <ErrorMsg error={error} />
      <Button type="submit">Create organization</Button>
    </form></Card>
  );
}

function Members({ handle }: { handle: string }) {
  const { data, error, reload } = useLoad(() => api.account(handle), `members/${handle}`);
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<Role>("publisher");
  const [problem, setProblem] = useState<unknown>();
  const act = async (f: () => Promise<unknown>) => {
    try { await f(); setProblem(undefined); reload(); } catch (err) { setProblem(err); }
  };
  return (
    <Card className="mt-6">
      <h3 className="mb-3 text-lg font-semibold tracking-tight">Members of {handle}</h3>
      <Loading error={error} ready={Boolean(data)} />
      <ul className="mb-4 divide-y divide-border">{data?.members?.map((m) => (
        <li key={m.email} className="flex items-center justify-between py-2">{m.email} ({m.role}) <Button variant="destructive" size="sm" onClick={() => void act(() => api.removeMember(handle, m.email))} aria-label={`Remove ${m.email}`}>Remove</Button></li>
      ))}</ul>
      <form onSubmit={(e) => { e.preventDefault(); void act(() => api.putMember(handle, { email, role })); setEmail(""); }}>
        <Field label={`Member email for ${handle}`}><Input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></Field>
        <Field label={`Role for ${handle}`}>
          <Select value={role} onChange={(e) => setRole(e.target.value as Role)}>
            <option value="owner">owner</option><option value="publisher">publisher</option><option value="member">member</option>
          </Select>
        </Field>
        <Button type="submit">Add or update member</Button>
      </form>
      <ErrorMsg error={problem} />
    </Card>
  );
}

export function Settings() {
  const { me, loading, refresh } = useAuth();
  if (loading) return <p>Loading...</p>;
  if (!me) return <Navigate to="/login" />;
  return (
    <section>
      <PageTitle sub={<>Signed in as {me.email}.</>}>Settings</PageTitle>
      <SectionTitle>Your accounts</SectionTitle>
      <Card className="p-0"><ul className="divide-y divide-border">{me.accounts.map((a) => (
        <li key={a.handle} className="flex items-center justify-between px-5 py-3"><Link to={`/${a.handle}`} className={linkClass}>{a.handle}</Link><Badge>{a.kind}, {a.role}</Badge></li>
      ))}</ul></Card>
      {me.accounts.filter((a) => a.kind === "organization" && a.role === "owner").map((a) => <Members key={a.handle} handle={a.handle} />)}
      <Orgs onCreated={() => void refresh()} />
      <Tokens />
    </section>
  );
}

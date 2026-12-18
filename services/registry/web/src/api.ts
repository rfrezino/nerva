// Typed client for services/registry/api/openapi.yaml. Types mirror its schemas; keep them in step by review.
export type Role = "owner" | "publisher" | "member";
export type Kind = "contract" | "package";
export interface Session { token: string; id: number; account?: { handle: string; kind: string } }
export interface Me { email: string; accounts: { handle: string; kind: "person" | "organization"; role: Role }[] }
export interface TokenInfo { id: number; name: string; created_at: string }
export interface NewToken { id: number; name: string; token: string }
export interface Member { email: string; role: Role }
export interface Account { handle: string; kind: "person" | "organization"; name: string; verified: boolean; members?: Member[] }
export interface ItemSummary { name: string; latest: string | null; versions: number }
export interface SatisfiedBy { owner: string; name: string; version: string; contract_version: string; status: string }
export interface VersionInfo { version: string; created_at: string; size_bytes: number; license?: string; yanked: boolean; downloads: number }
export interface ItemDetail { name: string; owner: string; versions: string[]; version_info: VersionInfo[]; downloads: number; satisfied_by?: SatisfiedBy[]; dependents?: { owner: string; name: string }[] }
export interface Meta { license?: string; repository?: string; homepage?: string; keywords?: string[] }
export interface SourceFile { path: string; content: string }
export interface VersionDetail {
  owner: string; name: string; version: string; description: string; files: SourceFile[]; source_sha256: string; size_bytes: number; meta: Meta; yanked: boolean; downloads: number; dependencies?: string[]; created_at: string;
  published_by?: string; satisfies?: { ref: string; status: string }[];
}
export interface SearchResult { contracts: { owner: string; name: string }[]; packages: { owner: string; name: string }[] }
export interface Limit { name: string; max: number; per_seconds: number | null; what: string }
export interface RecentItem { kind: Kind; owner: string; name: string; version: string; description: string; created_at: string }
export interface PublishBody extends Meta { version: string; description: string; files: SourceFile[]; satisfies?: string[]; dependencies?: string[] }

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
    this.name = "ApiError";
  }
}

const BASE = "/api/v1";
export const store = {
  get token() { return sessionStorage.getItem("token") ?? ""; },
  get tokenId() { return sessionStorage.getItem("token_id") ?? ""; },
  set(token: string, id: number) { sessionStorage.setItem("token", token); sessionStorage.setItem("token_id", String(id)); },
  clear() { sessionStorage.removeItem("token"); sessionStorage.removeItem("token_id"); },
};

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (store.token) headers["Authorization"] = `Bearer ${store.token}`;
  let res: Response;
  try {
    res = await fetch(BASE + path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  } catch {
    throw new ApiError(0, "Cannot reach the registry service");
  }
  const text = await res.text();
  if (!res.ok) {
    let message = res.statusText || `Error ${res.status}`;
    try { message = (JSON.parse(text) as { error?: string }).error ?? message; } catch { /* not JSON */ }
    throw new ApiError(res.status, message);
  }
  return (text ? JSON.parse(text) : undefined) as T;
}

const seg = (kind: Kind) => (kind === "contract" ? "contracts" : "packages");

export const api = {
  googleSignIn: (credential: string) => request<Session>("POST", "/auth/google", { credential }),
  me: () => request<Me>("GET", "/me"),
  listTokens: () => request<TokenInfo[]>("GET", "/tokens"),
  createToken: (name: string) => request<NewToken>("POST", "/tokens", { name }),
  revokeToken: (id: number | string) => request<void>("DELETE", `/tokens/${id}`),
  createOrg: (handle: string, name: string) => request<Account>("POST", "/orgs", { handle, name }),
  account: (handle: string) => request<Account>("GET", `/accounts/${handle}`),
  putMember: (handle: string, m: Member) => request<Member>("PUT", `/accounts/${handle}/members`, m),
  removeMember: (handle: string, email: string) => request<void>("DELETE", `/accounts/${handle}/members/${email}`),
  items: (handle: string, kind: Kind) => request<ItemSummary[]>("GET", `/accounts/${handle}/${seg(kind)}`),
  item: (handle: string, kind: Kind, name: string) => request<ItemDetail>("GET", `/accounts/${handle}/${seg(kind)}/${name}`),
  version: (handle: string, kind: Kind, name: string, version: string) =>
    request<VersionDetail>("GET", `/accounts/${handle}/${seg(kind)}/${name}/versions/${version}`),
  publish: (handle: string, kind: Kind, name: string, b: PublishBody) =>
    request<{ version: string }>("POST", `/accounts/${handle}/${seg(kind)}/${name}/versions`, b),
  yank: (handle: string, kind: Kind, name: string, version: string, yanked: boolean) =>
    request<{ yanked: boolean }>("POST", `/accounts/${handle}/${seg(kind)}/${name}/versions/${version}/${yanked ? "yank" : "unyank"}`),
  search: (term: string) => request<SearchResult>("GET", `/search/${term}`),
  recent: () => request<RecentItem[]>("GET", "/recent"),
  limits: () => request<Limit[]>("GET", "/limits"),
};

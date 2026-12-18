import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AuthProvider } from "./auth";
import { Dashboard } from "./pages/Dashboard";
import { Home } from "./pages/Home";
import { Item } from "./pages/Item";
import { Limits } from "./pages/Limits";
import { Login } from "./pages/Login";
import { Publish } from "./pages/Publish";

const json = (status: number, body: unknown) => new Response(status === 204 ? "" : JSON.stringify(body), { status });
const me = { email: "z@x.io", accounts: [{ handle: "zed", kind: "person", role: "owner" }] };

function mount(path: string, element: JSX.Element) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <AuthProvider>
        <Routes>
          <Route path="/login" element={<Login />} />
          <Route path="/dashboard" element={element} />
          <Route path="/publish" element={element} />
        </Routes>
      </AuthProvider>
    </MemoryRouter>,
  );
}

beforeEach(() => sessionStorage.clear());
afterEach(() => { cleanup(); vi.unstubAllGlobals(); vi.unstubAllEnvs(); delete window.google; });

// Google's script is not loaded in tests: `window.google` is a stand-in that hands the test the sign-in callback.
function stubGoogle() {
  const g = { callback: undefined as undefined | ((r: { credential: string }) => void), rendered: false };
  window.google = { accounts: { id: {
    initialize: (o) => { g.callback = o.callback; },
    renderButton: () => { g.rendered = true; },
  } } };
  return g;
}

test("a Google credential is exchanged for a session and lands on the dashboard", async () => {
  vi.stubEnv("VITE_GOOGLE_CLIENT_ID", "cid.apps.googleusercontent.com");
  const fetchMock = vi.fn(async (url: string, _init?: RequestInit) => {
    if (url.endsWith("/auth/google")) return json(200, { token: "tok", id: 3 });
    if (url.endsWith("/me")) return json(200, me);
    if (url.endsWith("/tokens")) return json(200, []);
    return json(404, { error: "unexpected " + url });
  });
  vi.stubGlobal("fetch", fetchMock);
  const g = stubGoogle();
  mount("/login", <Dashboard />);
  await waitFor(() => expect(g.rendered).toBe(true));
  g.callback?.({ credential: "a.b.c" });
  await screen.findByText(/Signed in as z@x.io/);
  expect(sessionStorage.getItem("token")).toBe("tok");
  expect(JSON.parse(fetchMock.mock.calls[0][1]?.body as string)).toEqual({ credential: "a.b.c" });
});

test("a refused credential shows the server message in an alert", async () => {
  vi.stubEnv("VITE_GOOGLE_CLIENT_ID", "cid.apps.googleusercontent.com");
  vi.stubGlobal("fetch", vi.fn(async () => json(403, { error: "this Google account is not allowed to sign in" })));
  const g = stubGoogle();
  mount("/login", <Dashboard />);
  await waitFor(() => expect(g.rendered).toBe(true));
  g.callback?.({ credential: "a.b.c" });
  expect((await screen.findByRole("alert")).textContent).toBe("this Google account is not allowed to sign in");
  expect(sessionStorage.getItem("token")).toBeNull();
});

test("without a client id the page says sign-in is not configured", async () => {
  vi.stubEnv("VITE_GOOGLE_CLIENT_ID", "");
  mount("/login", <Dashboard />);
  expect((await screen.findByRole("alert")).textContent).toMatch(/not configured/);
});

test("a new token is shown once and gone after it is dismissed", async () => {
  sessionStorage.setItem("token", "tok");
  vi.stubGlobal("fetch", vi.fn(async (url: string, init?: RequestInit) => {
    if (url.endsWith("/me")) return json(200, me);
    if (url.endsWith("/tokens") && init?.method === "POST") return json(201, { id: 9, name: "ci", token: "secret-value-123" });
    if (url.endsWith("/tokens")) return json(200, [{ id: 9, name: "ci", created_at: "now" }]);
    return json(404, { error: "unexpected" });
  }));
  mount("/dashboard", <Dashboard />);
  fireEvent.change(await screen.findByLabelText("Token name"), { target: { value: "ci" } });
  fireEvent.click(screen.getByRole("button", { name: "Create token" }));
  await screen.findByText("secret-value-123");
  fireEvent.click(screen.getByRole("button", { name: "I have copied it" }));
  await waitFor(() => expect(screen.queryByText("secret-value-123")).toBeNull());
});

test("the publish form explains problems and does not call the API", async () => {
  sessionStorage.setItem("token", "tok");
  const fetchMock = vi.fn(async (url: string) => (url.endsWith("/me") ? json(200, me) : json(500, { error: "must not be called" })));
  vi.stubGlobal("fetch", fetchMock);
  mount("/publish", <Publish />);
  fireEvent.change(await screen.findByLabelText("Name"), { target: { value: "Not Valid" } });
  fireEvent.change(screen.getByLabelText("Version"), { target: { value: "x" } });
  fireEvent.click(screen.getByRole("button", { name: "Publish" }));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toMatch(/Version must look like/);
  expect(alert.textContent).toMatch(/Choose at least one file/);
  expect(fetchMock.mock.calls.every(([u]) => (u as string).endsWith("/me"))).toBe(true);
});

test("the home page lists what was published recently", async () => {
  const recent = [{ kind: "package", owner: "demo", name: "mysql", version: "0.1.0", description: "MySQL over FFI", created_at: "2026-12-07T00:00:00Z" }];
  vi.stubGlobal("fetch", vi.fn(async (url: string) => (url.endsWith("/recent") ? json(200, recent) : json(404, { error: "unexpected " + url }))));
  render(<MemoryRouter><Home /></MemoryRouter>);
  const link = await screen.findByRole("link", { name: "demo.mysql" });
  expect(link.getAttribute("href")).toBe("/demo/packages/mysql");
  expect(screen.getByText(/0\.1\.0/)).toBeTruthy();
});

test("the home page says so when nothing was published", async () => {
  vi.stubGlobal("fetch", vi.fn(async () => json(200, [])));
  render(<MemoryRouter><Home /></MemoryRouter>);
  await screen.findByText("Nothing has been published yet.");
});

const item = {
  name: "mysql", owner: "demo", downloads: 7, dependents: [{ owner: "acme", name: "shop" }],
  versions: ["0.2.0", "0.1.0"],
  version_info: [
    { version: "0.2.0", created_at: "2026-12-07T00:00:00Z", size_bytes: 2048, license: "MIT", yanked: false, downloads: 5 },
    { version: "0.1.0", created_at: "2026-12-01T00:00:00Z", size_bytes: 1024, yanked: true, downloads: 2 },
  ],
};
const version = {
  owner: "demo", name: "mysql", version: "0.2.0", description: "MySQL over FFI", created_at: "2026-12-07T00:00:00Z", size_bytes: 2048, source_sha256: "abc123",
  yanked: false, downloads: 5, dependencies: ["acme.core@1.0.0"],
  meta: { license: "MIT", repository: "https://example.com/r", keywords: ["db"] }, satisfies: [{ ref: "demo.client@1.0.0", status: "claimed" }],
  files: [{ path: "README.md", content: "# Hello\n\n<img src=x onerror=alert(1)> **bold**" }, { path: "a.nrv", content: "class A {}" }],
};

function mountItem(calls: string[] = []) {
  vi.stubGlobal("fetch", vi.fn(async (url: string, init?: RequestInit) => {
    calls.push(`${init?.method ?? "GET"} ${url}`);
    if (url.endsWith("/me")) return json(200, me);
    if (url.endsWith("/yank")) return json(200, { yanked: true });
    return json(200, url.endsWith("/versions/0.2.0") ? version : item);
  }));
  return render(<MemoryRouter initialEntries={["/demo/packages/mysql"]}><AuthProvider><Routes><Route path="/:handle/packages/:name" element={<Item kind="package" />} /></Routes></AuthProvider></MemoryRouter>);
}

test("a package page shows the readme, metadata, versions and contracts", async () => {
  const { container } = mountItem();
  await screen.findByRole("heading", { name: "Hello" });
  expect(container.querySelector("img")).toBeNull(); // README html is not rendered
  expect(screen.getByText("MIT")).toBeTruthy();
  expect(screen.getByText("2.0 KiB")).toBeTruthy();
  fireEvent.click(screen.getByRole("tab", { name: "2 Versions" }));
  expect(screen.getByText("0.1.0", { selector: "span" })).toBeTruthy();
  expect(screen.getByText("yanked", { selector: "span" })).toBeTruthy();
  fireEvent.click(screen.getByRole("tab", { name: "Contracts (1)" }));
  expect(screen.getByRole("link", { name: "demo.client@1.0.0" }).getAttribute("href")).toBe("/demo/contracts/client");
  fireEvent.click(screen.getByRole("tab", { name: "Code" }));
  expect(screen.getByLabelText("file contents").textContent).toContain("# Hello");
});

test("a package page shows how to install it, its dependencies and its dependents", async () => {
  mountItem();
  await screen.findByRole("heading", { name: "Hello" });
  expect(screen.getByLabelText("install snippet").textContent).toBe('[dependencies]\nmysql = "demo.mysql@0.2.0"');
  fireEvent.click(screen.getByRole("tab", { name: "Dependencies (1)" }));
  expect(screen.getByRole("link", { name: "acme.core@1.0.0" }).getAttribute("href")).toBe("/acme/packages/core");
  fireEvent.click(screen.getByRole("tab", { name: "Dependents (1)" }));
  expect(screen.getByRole("link", { name: "acme.shop" }).getAttribute("href")).toBe("/acme/packages/shop");
});

test("only a member who may publish sees the yank button", async () => {
  mountItem();
  await screen.findByRole("heading", { name: "Hello" });
  expect(screen.queryByRole("button", { name: "Yank this version" })).toBeNull();
  cleanup();
  sessionStorage.setItem("token", "tok");
  vi.stubGlobal("fetch", vi.fn(async (url: string) => json(200, url.endsWith("/me") ? { email: "z@x.io", accounts: [{ handle: "other", kind: "person", role: "owner" }] } : url.endsWith("/versions/0.2.0") ? version : item)));
  render(<MemoryRouter initialEntries={["/demo/packages/mysql"]}><AuthProvider><Routes><Route path="/:handle/packages/:name" element={<Item kind="package" />} /></Routes></AuthProvider></MemoryRouter>);
  await screen.findByRole("heading", { name: "Hello" });
  expect(screen.queryByRole("button", { name: "Yank this version" })).toBeNull();
});

test("yanking posts to the yank route", async () => {
  sessionStorage.setItem("token", "tok");
  const calls: string[] = [];
  vi.stubGlobal("fetch", vi.fn(async (url: string, init?: RequestInit) => {
    calls.push(`${init?.method ?? "GET"} ${url}`);
    if (url.endsWith("/me")) return json(200, { email: "z@x.io", accounts: [{ handle: "demo", kind: "organization", role: "publisher" }] });
    if (url.endsWith("/yank")) return json(200, { yanked: true });
    return json(200, url.endsWith("/versions/0.2.0") ? version : item);
  }));
  render(<MemoryRouter initialEntries={["/demo/packages/mysql"]}><AuthProvider><Routes><Route path="/:handle/packages/:name" element={<Item kind="package" />} /></Routes></AuthProvider></MemoryRouter>);
  fireEvent.click(await screen.findByRole("button", { name: "Yank this version" }));
  await waitFor(() => expect(calls).toContain("POST /api/v1/accounts/demo/packages/mysql/versions/0.2.0/yank"));
});

test("the limits page lists what the server enforces", async () => {
  vi.stubGlobal("fetch", vi.fn(async () => json(200, [
    { name: "publish", max: 20, per_seconds: 3600, what: "versions published, per user" },
    { name: "version_bytes", max: 2097152, per_seconds: null, what: "bytes in one published version" },
  ])));
  render(<MemoryRouter><Limits /></MemoryRouter>);
  expect(await screen.findByText("20 per hour")).toBeTruthy();
  expect(screen.getByText("2,097,152")).toBeTruthy();
  expect(screen.getByText(/experimental registry/i)).toBeTruthy();
});

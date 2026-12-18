import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { api, ApiError, store } from "./api";

const reply = (status: number, body: string) => vi.fn().mockResolvedValue(new Response(status === 204 ? null : body, { status }));

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.unstubAllGlobals());

test("an error status becomes ApiError with the server message", async () => {
  vi.stubGlobal("fetch", reply(409, '{"error":"email is already registered with another identity"}'));
  await expect(api.googleSignIn("a.b.c")).rejects.toMatchObject({ status: 409, message: "email is already registered with another identity" });
});

test("a non-JSON error still produces an ApiError", async () => {
  vi.stubGlobal("fetch", reply(502, "bad gateway"));
  const err = await api.me().catch((e) => e);
  expect(err).toBeInstanceOf(ApiError);
  expect(err.status).toBe(502);
});

test("a network failure is reported as status 0", async () => {
  vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new TypeError("down")));
  await expect(api.me()).rejects.toMatchObject({ status: 0 });
});

test("the stored token is sent as a bearer header and 204 gives undefined", async () => {
  store.set("abc", 7);
  const fetchMock = reply(204, "");
  vi.stubGlobal("fetch", fetchMock);
  await expect(api.revokeToken(7)).resolves.toBeUndefined();
  const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
  expect(url).toBe("/api/v1/tokens/7");
  expect(init.method).toBe("DELETE");
  expect((init.headers as Record<string, string>).Authorization).toBe("Bearer abc");
});

test("routes use the plural path for each kind", async () => {
  const fetchMock = reply(200, "[]");
  vi.stubGlobal("fetch", fetchMock);
  await api.items("acme", "package");
  expect((fetchMock.mock.calls[0] as [string])[0]).toBe("/api/v1/accounts/acme/packages");
});

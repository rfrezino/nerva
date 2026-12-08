import { expect, test } from "vitest";
import { validatePublish } from "./publish";

const ok = { kind: "contract" as const, name: "ledger", version: "1.2", files: [{ path: "domain/ledger.nrv", content: "contract L {}" }], satisfies: [] };

test("a valid contract passes", () => expect(validatePublish(ok)).toEqual([]));

test("version, name, path and reference rules are checked", () => {
  const errors = validatePublish({ ...ok, name: "Bad Name", version: "v1", files: [{ path: "../x.nrv", content: "" }], satisfies: ["nope"] }).join("\n");
  expect(errors).toMatch(/Name/);
  expect(errors).toMatch(/Version/);
  expect(errors).toMatch(/File path not allowed/);
  expect(errors).toMatch(/Contract reference/);
});

test("no files, duplicate paths and oversize content are rejected", () => {
  expect(validatePublish({ ...ok, files: [] })).toContain("Choose at least one file.");
  expect(validatePublish({ ...ok, files: [ok.files[0]!, ok.files[0]!] })).toContain("File paths must be unique.");
  expect(validatePublish({ ...ok, files: [{ path: "a.nrv", content: "x".repeat(1024 * 1024) }] }).join()).toMatch(/too large/);
});

test("pre-release versions follow semver and build metadata is refused", () => {
  const errs = (version: string) => validatePublish({ ...ok, version });
  for (const v of ["1.0.0-rc.1", "1.0.0-alpha", "2.3.4-beta.11", "1.0.0-0", "1.0.0-x-y.7"]) expect(errs(v), v).toEqual([]);
  for (const v of ["1.2-rc.1", "1.0.0-", "1.0.0-01", "1.0.0-a..b", "1.0.0-a_b", "1.0.0+build", "1.0.0-rc.1+b"]) expect(errs(v).join(), v).toMatch(/Version/);
});

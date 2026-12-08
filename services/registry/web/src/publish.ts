import type { Kind, SourceFile } from "./api";

const PRE_ID = "(0|[1-9][0-9]{0,8}|[0-9]*[A-Za-z-][0-9A-Za-z-]*)";
// 1, 1.2, 1.2.3 or a semver pre-release of a full version (1.2.3-rc.1); build metadata (+x) is not accepted.
const VERSION = `[0-9]+(\\.[0-9]+){0,2}|[0-9]+\\.[0-9]+\\.[0-9]+-${PRE_ID}(\\.${PRE_ID})*`;
export const VERSION_RE = new RegExp(`^(${VERSION})$`);
export const NAME_RE = /^[a-z0-9][a-z0-9_-]{0,63}$/;
export const PATH_RE = /^([a-z0-9_./-]+\.nrv|nerva\.toml|README\.md)$/;
export const REF_RE = new RegExp(`^[a-z][a-z0-9-]{1,38}\\.[a-z0-9][a-z0-9_-]{0,63}@(${VERSION})$`);
export const MAX_BYTES = 1024 * 1024;

export interface PublishInput { kind: Kind; name: string; version: string; files: SourceFile[]; satisfies: string[] }

// Mirrors the database rules so the form can say what is wrong before sending; the server re-checks everything.
export function validatePublish(i: PublishInput): string[] {
  const errors: string[] = [];
  if (!NAME_RE.test(i.name)) errors.push("Name: 1-64 characters of a-z, 0-9, _ and -.");
  if (!VERSION_RE.test(i.version) || i.version.length > 40) errors.push("Version must look like 1, 1.2, 1.2.3 or 1.2.3-rc.1.");
  if (i.files.length === 0) errors.push("Choose at least one file.");
  for (const f of i.files) {
    if (!PATH_RE.test(f.path) || f.path.includes("..") || f.path.startsWith("/")) {
      errors.push(`File path not allowed: ${f.path} (use lowercase .nrv files, nerva.toml or README.md).`);
    }
  }
  if (new Set(i.files.map((f) => f.path)).size !== i.files.length) errors.push("File paths must be unique.");
  const bytes = i.files.reduce((n, f) => n + new TextEncoder().encode(f.path + f.content).length, 0);
  if (bytes > MAX_BYTES - 16 * 1024) errors.push("Files are too large: the limit is 1 MiB in total.");
  for (const r of i.satisfies) if (!REF_RE.test(r)) errors.push(`Contract reference "${r}" must look like owner.contract@1.`);
  return errors;
}

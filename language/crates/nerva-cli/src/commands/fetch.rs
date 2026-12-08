use crate::registry::{self, checksum, parse_ref, semver::{self, Req}};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;

/// `nerva fetch <dir> [--registry=<url>] [--update]`: installs the `[dependencies]` of `nerva.toml` (and theirs)
/// into `.nerva/deps/<owner>.<name>@<version>/` and writes `nerva.lock`. Requirements are ranges (`^1.2`, `>=1,<2`, a bare
/// version is exact). A `nerva.lock` that still satisfies every requirement is used as is, so installs are
/// reproducible; `--update` or an out-of-date lock resolves again. Each package comes as the registry's `.nrvpkg`
/// archive and is accepted only when the archive's sha256 and the checksum of its files match what the registry
/// reports. Send `NERVA_TOKEN` (optional) so the download is counted once for you.
/// Each manifest entry is its own instance (`owner.name@version`) with a private scope, so two versions of one
/// package can coexist. Shortcut: an entry reuses an already-chosen instance it accepts, else takes the highest
/// version, with no backtracking; upgrade with a real solver if graphs get large (RFC-015).
pub(super) fn run(args: &[String], path: &str) -> i32 {
    match fetch(args, Path::new(path)) {
        Ok(n) => {
            println!("fetched {n} package(s)");
            0
        }
        Err(m) => {
            eprintln!("nerva fetch: {m}");
            1
        }
    }
}

/// Checks that the manifest's dependencies can be resolved against the registry (used by `nerva publish`).
pub(super) fn resolve_only(args: &[String], manifest: &Path) -> Result<(), String> {
    let mut client = Client::new(registry::base(args));
    resolve(&mut client, &manifest_deps(manifest)?).map(|_| ())
}

/// One dependency entry: `owner.name` with its requirement.
type Root = Vec<(String, Req)>;

struct Client {
    base: String,
    token: Option<String>,
    versions: HashMap<String, Vec<(String, bool)>>,
    deps: HashMap<String, Vec<String>>,
}

impl Client {
    fn new(base: String) -> Client {
        Client { base, token: std::env::var("NERVA_TOKEN").ok(), versions: HashMap::new(), deps: HashMap::new() }
    }

    fn url(&self, key: &str) -> String {
        let (o, n) = key.split_once('.').unwrap_or((key, ""));
        format!("{}/accounts/{o}/packages/{n}", self.base)
    }

    fn versions_of(&mut self, key: &str) -> Result<Vec<(String, bool)>, String> {
        if let Some(v) = self.versions.get(key) {
            return Ok(v.clone());
        }
        let j = registry::get(&self.url(key), self.token.as_deref()).map_err(|m| format!("{key}: {m}"))?;
        let vs: Vec<(String, bool)> = j["version_info"].as_array().into_iter().flatten().filter_map(|i| Some((i["version"].as_str()?.to_string(), i["yanked"] == true))).collect();
        self.versions.insert(key.into(), vs.clone());
        Ok(vs)
    }

    fn version(&self, key: &str, v: &str) -> Result<serde_json::Value, String> {
        registry::get(&format!("{}/versions/{v}", self.url(key)), self.token.as_deref()).map_err(|m| format!("{key}@{v}: {m}"))
    }

    fn deps_of(&mut self, key: &str, v: &str) -> Result<Vec<String>, String> {
        let id = format!("{key}@{v}");
        if let Some(d) = self.deps.get(&id) {
            return Ok(d.clone());
        }
        let d: Vec<String> = self.version(key, v)?["dependencies"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(str::to_string)).collect();
        self.deps.insert(id, d.clone());
        Ok(d)
    }
}

fn parse_dep(r: &str) -> Result<(String, Req), String> {
    let (o, n, req) = parse_ref(r).ok_or_else(|| format!("bad dependency `{r}`, expected owner.name@requirement"))?;
    Ok((format!("{o}.{n}"), Req::parse(&req).map_err(|m| format!("dependency `{r}`: {m}"))?))
}

/// The `[dependencies]` of a manifest; a missing file or table means none.
fn manifest_deps(manifest: &Path) -> Result<Root, String> {
    let Ok(text) = std::fs::read_to_string(manifest) else { return Ok(vec![]) };
    let table = text.parse::<toml::Table>().map_err(|_| format!("{} is not valid TOML", manifest.display()))?;
    table.get("dependencies").and_then(|d| d.as_table()).into_iter().flat_map(|d| d.values()).filter_map(|v| v.as_str()).map(parse_dep).collect()
}

/// The instance graph: `roots` is one id (`owner.name@version`) per manifest entry, `packages` maps each
/// instance to the ids of its own `[dependencies]` entries (its private scope).
struct Graph {
    roots: Vec<String>,
    packages: BTreeMap<String, Vec<String>>,
}

/// Picks the instance for one entry: an instance already chosen for that package when it satisfies `req`
/// (keeps the graph small), else the highest non-yanked version meeting `req`. Returns the id and whether it is new.
fn choose(client: &mut Client, chosen: &mut BTreeMap<String, Vec<semver::Version>>, key: &str, req: &Req, who: &str) -> Result<(String, bool), String> {
    let have = chosen.entry(key.to_string()).or_default();
    if let Some(v) = have.iter().filter(|v| req.matches(v)).max() {
        return Ok((format!("{key}@{v}"), false));
    }
    let vs = client.versions_of(key)?;
    let v = semver::pick(std::slice::from_ref(req), &vs).and_then(|v| semver::Version::parse(&v).ok()).ok_or_else(|| {
        format!("no version of {key} satisfies `{}` (asked by {who}); it has {}", req.text, vs.iter().map(|v| v.0.as_str()).collect::<Vec<_>>().join(", "))
    })?;
    have.push(v.clone());
    Ok((format!("{key}@{v}"), true))
}

/// Graph walk, breadth first: every manifest entry (the root's, then each new instance's) becomes an instance;
/// instances dedupe by id, so cycles end at an already-visited id. No cross-entry conflicts: two entries that
/// need different versions of one package get two instances (RFC-015).
fn resolve(client: &mut Client, root: &Root) -> Result<Graph, String> {
    let mut chosen = BTreeMap::new();
    let mut queue = std::collections::VecDeque::new();
    let mut g = Graph { roots: vec![], packages: BTreeMap::new() };
    for (k, r) in root {
        let (id, new) = choose(client, &mut chosen, k, r, "nerva.toml")?;
        if new {
            queue.push_back(id.clone());
        }
        g.roots.push(id);
    }
    while let Some(id) = queue.pop_front() {
        let (k, v) = id.split_once('@').unwrap_or((&id, ""));
        let mut scope = vec![];
        for d in client.deps_of(k, v)? {
            let (dk, r) = parse_dep(&d).map_err(|m| format!("{id}: {m}"))?;
            let (did, new) = choose(client, &mut chosen, &dk, &r, &id)?;
            if new {
                queue.push_back(did.clone());
            }
            scope.push(did);
        }
        scope.sort();
        scope.dedup();
        g.packages.insert(id, scope);
    }
    Ok(g)
}

/// `nerva.lock`: the roots (None for an old-format lock) and `owner.name@version` -> (sha256, dependencies).
type Lock = (Option<Vec<String>>, BTreeMap<String, (String, Vec<String>)>);

fn read_lock(path: &Path) -> Lock {
    let table = std::fs::read_to_string(path).ok().and_then(|t| t.parse::<toml::Table>().ok()).unwrap_or_default();
    let s = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let list = |v: Option<&toml::Value>| v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>());
    let pkgs = table.get("package").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|p| p.as_table());
    let pkgs = pkgs.map(|p| (format!("{}.{}@{}", s(p, "owner"), s(p, "name"), s(p, "version")), (s(p, "sha256"), list(p.get("dependencies")).unwrap_or_default()))).collect();
    (list(table.get("roots")), pkgs)
}

fn fetch(args: &[String], root: &Path) -> Result<usize, String> {
    let mut client = Client::new(registry::base(args));
    let wanted = manifest_deps(&root.join("nerva.toml"))?;
    let (lock_roots, lock) = read_lock(&root.join("nerva.lock"));
    let update = args.iter().any(|a| a == "--update");
    let in_lock = |id: &str, k: &str, r: &Req| id.split_once('@').is_some_and(|(ik, v)| ik == k && semver::Version::parse(v).is_ok_and(|v| r.matches(&v)));
    let lock_ok = !update
        && lock_roots.as_ref().is_some_and(|rs| rs.len() == wanted.len() && wanted.iter().all(|(k, r)| rs.iter().any(|id| in_lock(id, k, r))))
        && lock_roots.iter().flatten().all(|id| lock.contains_key(id));
    let graph = if lock_ok {
        Graph { roots: lock_roots.unwrap_or_default(), packages: lock.iter().map(|(id, (_, d))| (id.clone(), d.clone())).collect() }
    } else {
        if !lock.is_empty() && !update {
            eprintln!("nerva.lock is out of date, resolving");
        }
        resolve(&mut client, &wanted)?
    };
    let pin = crate::toolchain::read_pin(root)?.and_then(|p| semver::Version::parse(&p).ok());
    let nerva_dir = root.join(".nerva");
    let staging = nerva_dir.join("deps-staging");
    let _ = std::fs::remove_dir_all(&staging);
    let mut sums: BTreeMap<String, String> = BTreeMap::new();
    for id in graph.packages.keys() {
        let (key, v) = id.split_once('@').unwrap_or((id, ""));
        // a recorded sha256 (even from an old-format lock) must still match
        let locked = lock.get(id).map(|l| l.0.as_str()).filter(|_| !update);
        match install(&client, key, v, locked, &staging.join(id), pin.as_ref()) {
            Ok(sum) => sums.insert(id.clone(), sum),
            Err(m) => {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(m);
            }
        };
    }
    // everything verified: only now replace the installed dependencies (stale versions and legacy folders go)
    let deps_dir = nerva_dir.join("deps");
    let _ = std::fs::remove_dir_all(&deps_dir);
    if staging.exists() {
        std::fs::rename(&staging, &deps_dir).map_err(|e| format!("cannot install into {}: {e}", deps_dir.display()))?;
    }
    let quoted = |ids: &[String]| ids.iter().map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(", ");
    let mut lock_text = format!("# Written by `nerva fetch`. Do not edit.\nroots = [{}]\n", quoted(&graph.roots));
    for (id, sum) in &sums {
        let (key, v) = id.split_once('@').unwrap_or((id, ""));
        let (o, n) = key.split_once('.').unwrap_or((key, ""));
        lock_text += &format!("\n[[package]]\nowner = \"{o}\"\nname = \"{n}\"\nversion = \"{v}\"\nsha256 = \"{sum}\"\ndependencies = [{}]\n", quoted(&graph.packages[id]));
    }
    let lock_path = root.join("nerva.lock");
    let old = std::fs::read_to_string(&lock_path).unwrap_or_default();
    let tail = crate::toolchain::toolchain_tail(&old);
    if !tail.is_empty() {
        lock_text += &format!("\n{tail}");
    }
    if std::fs::read_to_string(&lock_path).ok().as_deref() != Some(&lock_text) {
        std::fs::write(&lock_path, lock_text).map_err(|_| "cannot write nerva.lock".to_string())?;
    }
    Ok(sums.len())
}

/// Downloads, verifies and writes one package into `dest`; returns the files' checksum (the lock's sha256).
fn install(client: &Client, key: &str, v: &str, locked: Option<&str>, dest: &Path, pin: Option<&semver::Version>) -> Result<String, String> {
    let r = format!("{key}@{v}");
    let (_, name) = key.split_once('.').unwrap_or((key, ""));
    let meta = client.version(key, v)?;
    let (Some(source), Some(archive_sha)) = (meta["source_sha256"].as_str(), meta["archive_sha256"].as_str()) else {
        return Err(format!("{r}: the registry has no archive for this version"));
    };
    if let Some(l) = locked.filter(|l| *l != source) {
        return Err(format!("{r}: the version changed on the registry (nerva.lock has {l}, the registry has {source}); run `nerva fetch --update` only if you trust it"));
    }
    if meta["yanked"] == true {
        eprintln!("warning: {r} is yanked");
    }
    let bytes = registry::get_bytes(&format!("{}/versions/{v}/archive", client.url(key)), client.token.as_deref()).map_err(|m| format!("{r}: {m}"))?;
    if hex::encode(Sha256::digest(&bytes)) != archive_sha {
        return Err(format!("{r}: the archive does not match the registry's sha256"));
    }
    let files = unpack(&bytes, &format!("{name}-{v}/")).map_err(|m| format!("{r}: {m}"))?;
    if let (Some(pin), Some((_, m))) = (pin, files.iter().find(|f| f.0 == "nerva.toml")) {
        let req = m.parse::<toml::Table>().ok().and_then(|t| t.get("package")?.get("nerva")?.as_str().map(str::to_string));
        if let Some(req) = req.filter(|q| !Req::parse(q).is_ok_and(|q| q.matches(pin))) {
            return Err(format!("{r}: requires nerva {req} but this project pins nerva {pin}"));
        }
    }
    let sum = checksum(&files);
    if sum != source {
        return Err(format!("{r}: the archive's files do not match the registry's checksum"));
    }
    for (p, c) in &files {
        let target = dest.join(p);
        std::fs::create_dir_all(target.parent().unwrap_or(dest)).and_then(|_| std::fs::write(&target, c)).map_err(|_| format!("cannot write {}", target.display()))?;
    }
    Ok(sum)
}

/// The regular files of a tar.gz, all under `prefix`, as `(path below prefix, bytes)`. Anything else is refused.
pub(crate) fn unpack_raw(bytes: &[u8], prefix: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = vec![];
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes).take(64 << 20));
    for e in archive.entries().map_err(|e| format!("not a valid archive: {e}"))? {
        let mut e = e.map_err(|e| format!("not a valid archive: {e}"))?;
        if !e.header().entry_type().is_file() {
            return Err("the archive holds something other than regular files".into());
        }
        let full = e.path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        let rel = full.strip_prefix(prefix).filter(|r| !r.is_empty() && !r.starts_with('/') && !r.split('/').any(|c| c == ".." || c.is_empty())).ok_or_else(|| format!("unsafe file path `{full}` in the archive"))?.to_string();
        let mut data = vec![];
        e.read_to_end(&mut data).map_err(|e| format!("cannot read `{full}`: {e}"))?;
        files.push((rel, data));
    }
    Ok(files)
}

/// Like `unpack_raw`, but every file must be UTF-8 text.
fn unpack(bytes: &[u8], prefix: &str) -> Result<Vec<(String, String)>, String> {
    unpack_raw(bytes, prefix)?.into_iter().map(|(p, d)| String::from_utf8(d).map(|t| (p.clone(), t)).map_err(|_| format!("`{prefix}{p}` is not UTF-8 text"))).collect()
}

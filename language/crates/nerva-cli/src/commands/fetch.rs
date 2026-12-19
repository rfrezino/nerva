use crate::registry::{self, config::Registries, checksum, parse_ref, semver::{self, Req}};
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
    match fetch(args, Path::new(path)).and_then(|n| restore_blueprint(args, Path::new(path)).map(|_| n)) {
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

/// The copy of each adopted blueprint's `BLUEPRINT.json` an app keeps in `.nerva/blueprints/<name>/`, checked against `nerva.lock`: the
/// slots come from there, never from the app's own manifest. A blueprint read from a folder needs no copy.
pub(crate) fn restore_blueprint(args: &[String], root: &Path) -> Result<(), String> {
    let mut locks = crate::project::blueprint_locks(root);
    for lock in locks.iter_mut().filter(|l| !l.id.is_empty()) {
        if !lock.source.is_empty() {
            // a folder blueprint is read in place: `fetch` accepts what it holds now by pinning its checksum again
            if let Ok(text) = std::fs::read_to_string(root.join(&lock.source).join("BLUEPRINT.json")) {
                lock.sha256 = crate::project::sha(&text);
            }
            continue;
        }
        let copy = root.join(format!(".nerva/blueprints/{}/BLUEPRINT.json", lock.name));
        if std::fs::read_to_string(&copy).is_ok_and(|t| crate::project::sha(&t) == lock.sha256) {
            continue;
        }
        let (key, version) = lock.id.split_once('@').ok_or("nerva.lock records a blueprint without a version")?;
        let (_, files) = download_matching(args, key, &Req::parse(version)?)?;
        let json = files.iter().find(|f| f.0 == "BLUEPRINT.json").map(|f| f.1.clone()).ok_or_else(|| format!("{} has no BLUEPRINT.json", lock.id))?;
        if !lock.sha256.is_empty() && crate::project::sha(&json) != lock.sha256 {
            return Err(format!("{} on the registry differs from the checksum in nerva.lock; refusing to use it", lock.id));
        }
        std::fs::create_dir_all(copy.parent().unwrap_or(root)).and_then(|_| std::fs::write(&copy, &json)).map_err(|e| format!("cannot write {}: {e}", copy.display()))?;
        lock.sha256 = crate::project::sha(&json);
    }
    if locks.is_empty() {
        return Ok(());
    }
    crate::project::set_blueprint_locks(root, &locks)
}

/// `nerva fetch` for another command (`new --from`): the number of packages installed into `dir`.
pub(crate) fn fetch_into(args: &[String], dir: &Path) -> Result<usize, String> {
    fetch(args, dir)
}

/// Checks that the manifest's dependencies can be resolved against the registry (used by `nerva publish`).
pub(super) fn resolve_only(args: &[String], manifest: &Path) -> Result<(), String> {
    let mut client = Client::new(args, manifest.parent().unwrap_or(Path::new(".")))?;
    let wanted = manifest_deps(&client, manifest)?;
    resolve(&mut client, &wanted).map(|_| ())
}

/// One dependency entry: `owner.name`, its requirement, and the registry URL it names (None: the default one).
type Root = Vec<(String, Req, Option<String>)>;

struct Client {
    regs: Registries,
    /// the default registry's URL
    default: String,
    /// the registry URL each `owner.name` comes from; transitive dependencies use their parent's
    of: HashMap<String, String>,
    /// `packages` or `contracts`, found by asking the registry (a contract is published under another path)
    kinds: std::cell::RefCell<HashMap<String, &'static str>>,
    versions: HashMap<String, Vec<(String, bool)>>,
    deps: HashMap<String, Vec<String>>,
}

impl Client {
    fn new(args: &[String], project: &Path) -> Result<Client, String> {
        let regs = Registries::load(project)?;
        let default = regs.pick(args)?.0;
        Ok(Client { regs, default, of: HashMap::new(), kinds: Default::default(), versions: HashMap::new(), deps: HashMap::new() })
    }

    fn registry(&self, key: &str) -> &str {
        self.of.get(key).unwrap_or(&self.default)
    }

    /// The API key for the registry a package comes from.
    fn token(&self, key: &str) -> Option<String> {
        registry::config::token(&self.regs.key_of(self.registry(key)))
    }

    /// Records where a package comes from; one package cannot come from two registries.
    fn place(&mut self, key: &str, url: &str) -> Result<(), String> {
        match self.of.get(key) {
            Some(u) if u != url => Err(format!("{key} is asked for from two registries ({u} and {url})")),
            _ => {
                self.of.insert(key.into(), url.into());
                Ok(())
            }
        }
    }

    fn url(&self, key: &str) -> String {
        let (o, n) = key.split_once('.').unwrap_or((key, ""));
        let base = format!("{}/accounts/{o}", registry::api(self.registry(key)));
        let known = self.kinds.borrow().get(key).copied();
        let kind = known.unwrap_or_else(|| {
            let probe = registry::get(&format!("{base}/packages/{n}"), self.token(key).as_deref());
            let kind = if probe.as_ref().is_err_and(|m| m.contains("answered 404")) { "contracts" } else { "packages" };
            self.kinds.borrow_mut().insert(key.into(), kind);
            kind
        });
        format!("{base}/{kind}/{n}")
    }

    fn versions_of(&mut self, key: &str) -> Result<Vec<(String, bool)>, String> {
        if let Some(v) = self.versions.get(key) {
            return Ok(v.clone());
        }
        let j = registry::get(&self.url(key), self.token(key).as_deref()).map_err(|m| format!("{key}: {m}"))?;
        let vs: Vec<(String, bool)> = j["version_info"].as_array().into_iter().flatten().filter_map(|i| Some((i["version"].as_str()?.to_string(), i["withdrawn"] == true))).collect();
        self.versions.insert(key.into(), vs.clone());
        Ok(vs)
    }

    fn version(&self, key: &str, v: &str) -> Result<serde_json::Value, String> {
        registry::get(&format!("{}/versions/{v}", self.url(key)), self.token(key).as_deref()).map_err(|m| format!("{key}@{v}: {m}"))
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

/// A manifest entry is `"owner.name@req"` (the default registry) or `{ ref = "owner.name@req", registry = "name" }`.
fn parse_entry(client: &Client, v: &toml::Value) -> Result<(String, Req, Option<String>), String> {
    let (r, reg) = match v {
        toml::Value::String(s) => (s.as_str(), None),
        toml::Value::Table(t) => (t.get("ref").and_then(|r| r.as_str()).ok_or("a dependency table needs `ref = \"owner.name@req\"`")?, t.get("registry").and_then(|r| r.as_str())),
        _ => return Err("a dependency is a string or a table with `ref`".into()),
    };
    let (k, req) = parse_dep(r)?;
    Ok((k, req, reg.map(|n| client.regs.find(n).map(|f| f.0)).transpose()?))
}

/// The `[dependencies]` of a manifest; a missing file or table means none.
fn manifest_deps(client: &Client, manifest: &Path) -> Result<Root, String> {
    let Ok(text) = std::fs::read_to_string(manifest) else { return Ok(vec![]) };
    let table = text.parse::<toml::Table>().map_err(|_| format!("{} is not valid TOML", manifest.display()))?;
    table.get("dependencies").and_then(|d| d.as_table()).into_iter().flat_map(|d| d.values()).map(|v| parse_entry(client, v)).collect()
}

/// The instance graph: `roots` is one id (`owner.name@version`) per manifest entry, `packages` maps each
/// instance to the ids of its own `[dependencies]` entries (its private scope).
struct Graph {
    roots: Vec<String>,
    packages: BTreeMap<String, Vec<String>>,
}

/// Picks the instance for one entry: an instance already chosen for that package when it satisfies `req`
/// (keeps the graph small), else the highest non-withdrawn version meeting `req`. Returns the id and whether it is new.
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
    for (k, r, reg) in root {
        let url = reg.clone().unwrap_or_else(|| client.default.clone());
        client.place(k, &url)?;
        let (id, new) = choose(client, &mut chosen, k, r, "nerva.toml")?;
        if new {
            queue.push_back(id.clone());
        }
        g.roots.push(id);
    }
    while let Some(id) = queue.pop_front() {
        let (k, v) = id.split_once('@').unwrap_or((&id, ""));
        let mut scope = vec![];
        let parent = client.registry(k).to_string();
        for d in client.deps_of(k, v)? {
            let (dk, r) = parse_dep(&d).map_err(|m| format!("{id}: {m}"))?;
            client.place(&dk, &parent)?;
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

/// `nerva.lock`: the roots (None for an old-format lock) and `owner.name@version` -> (sha256, dependencies, registry URL, is a contract).
type Lock = (Option<Vec<String>>, BTreeMap<String, (String, Vec<String>, String, bool)>);

fn read_lock(path: &Path) -> Lock {
    let table = std::fs::read_to_string(path).ok().and_then(|t| t.parse::<toml::Table>().ok()).unwrap_or_default();
    let s = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let list = |v: Option<&toml::Value>| v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>());
    let pkgs = table.get("package").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|p| p.as_table());
    let pkgs = pkgs.map(|p| (format!("{}.{}@{}", s(p, "owner"), s(p, "name"), s(p, "version")), (s(p, "sha256"), list(p.get("dependencies")).unwrap_or_default(), s(p, "registry"), s(p, "kind") == "contract"))).collect();
    (list(table.get("roots")), pkgs)
}

/// The dependencies of a blueprint's manifest as the lock resolved them (for `BLUEPRINT.json`): every entry of
/// `[dependencies]` must have a root in `nerva.lock` whose version satisfies it, else the error says to run `nerva fetch`.
fn dir_of(rel: &str, base: &Path) -> std::path::PathBuf {
    base.join(rel).join("nerva.toml")
}

pub(crate) fn locked_parts(base: &Path) -> Result<Vec<crate::blueprint::manifest::Part>, String> {
    let text = std::fs::read_to_string(base.join("nerva.toml")).map_err(|_| "no nerva.toml in the project".to_string())?;
    let table = text.parse::<toml::Table>().map_err(|_| "nerva.toml is not valid TOML".to_string())?;
    let entries: Vec<&toml::Value> = table.get("dependencies").and_then(|d| d.as_table()).into_iter().flat_map(|d| d.values()).collect();
    // parts in other folders (`[packages]`): no lock, no registry; the version and kind are read from the folder's own manifest
    let mut local = vec![];
    for (name, dir) in table.get("packages").and_then(|p| p.as_table()).into_iter().flatten() {
        let dir = dir.as_str().ok_or_else(|| format!("[packages] {name} must be a folder path"))?;
        let m = std::fs::read_to_string(dir_of(dir, base)).ok().and_then(|t| t.parse::<toml::Table>().ok());
        let field = |t: &str, k: &str| m.as_ref().and_then(|m| m.get(t)?.get(k)?.as_str().map(String::from)).unwrap_or_default();
        let kind = if field("project", "type") == "contract" { "contract" } else { "package" };
        local.push(crate::blueprint::manifest::Part { reference: name.clone(), requirement: "folder".into(), version: field("package", "version"), kind: kind.into(), sha256: String::new(), registry: format!("folder:{dir}") });
    }
    if entries.is_empty() {
        local.sort_by(|a, b| a.reference.cmp(&b.reference));
        return Ok(local);
    }
    let again = format!("run `nerva fetch {}`", base.display());
    let (roots, lock) = read_lock(&base.join("nerva.lock"));
    let roots = roots.filter(|r| r.len() == entries.len()).ok_or_else(|| format!("nerva.lock is missing or does not match [dependencies]: {again}"))?;
    let mut parts = vec![];
    for e in entries {
        let r = match e {
            toml::Value::String(s) => s.as_str(),
            toml::Value::Table(t) => t.get("ref").and_then(|r| r.as_str()).ok_or("a dependency table needs `ref = \"owner.name@req\"`")?,
            _ => return Err("a dependency is a string or a table with `ref`".into()),
        };
        let (key, req) = parse_dep(r)?;
        let id = roots.iter().find(|id| id.split_once('@').is_some_and(|(k, v)| k == key && semver::Version::parse(v).is_ok_and(|v| req.matches(&v)))).ok_or_else(|| format!("nerva.lock has no version of {key} that satisfies `{}`: {again}", req.text))?;
        let (sha256, _, registry, contract) = lock.get(id).ok_or_else(|| format!("nerva.lock does not list {id}: {again}"))?;
        let version = id.split_once('@').map_or("", |p| p.1).to_string();
        parts.push(crate::blueprint::manifest::Part { reference: key, requirement: req.text.clone(), version, kind: if *contract { "contract" } else { "package" }.into(), sha256: sha256.clone(), registry: registry.clone() });
    }
    parts.extend(local);
    parts.sort_by(|a, b| (&a.reference, &a.version).cmp(&(&b.reference, &b.version)));
    Ok(parts)
}

fn fetch(args: &[String], root: &Path) -> Result<usize, String> {
    let mut client = Client::new(args, root)?;
    let wanted = manifest_deps(&client, &root.join("nerva.toml"))?;
    let (lock_roots, lock) = read_lock(&root.join("nerva.lock"));
    let update = args.iter().any(|a| a == "--update");
    // the lock must name the registry the manifest asks for (an old lock without one counts as the default)
    let in_lock = |id: &str, k: &str, r: &Req, reg: &Option<String>| {
        let url = reg.as_deref().unwrap_or(&client.default);
        id.split_once('@').is_some_and(|(ik, v)| ik == k && semver::Version::parse(v).is_ok_and(|v| r.matches(&v))) && lock.get(id).is_some_and(|l| l.2.is_empty() && url == client.default || l.2 == url)
    };
    let lock_ok = !update
        && lock_roots.as_ref().is_some_and(|rs| rs.len() == wanted.len() && wanted.iter().all(|(k, r, reg)| rs.iter().any(|id| in_lock(id, k, r, reg))))
        && lock_roots.iter().flatten().all(|id| lock.contains_key(id));
    if lock_ok {
        for (id, l) in &lock {
            let key = id.split_once('@').map_or(id.as_str(), |p| p.0).to_string();
            let url = if l.2.is_empty() { client.default.clone() } else { l.2.clone() };
            client.place(&key, &url)?;
            client.kinds.borrow_mut().insert(key, if l.3 { "contracts" } else { "packages" });
        }
    }
    let graph = if lock_ok {
        Graph { roots: lock_roots.unwrap_or_default(), packages: lock.iter().map(|(id, (_, d, _, _))| (id.clone(), d.clone())).collect() }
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
        lock_text += &format!("\n[[package]]\nowner = \"{o}\"\nname = \"{n}\"\nversion = \"{v}\"\nsha256 = \"{sum}\"\ndependencies = [{}]\nregistry = \"{}\"\n", quoted(&graph.packages[id]), client.registry(key));
        if client.kinds.borrow().get(key) == Some(&"contracts") {
            lock_text += "kind = \"contract\"\n";
        }
    }
    let lock_path = root.join("nerva.lock");
    let old = std::fs::read_to_string(&lock_path).unwrap_or_default();
    let blueprints = crate::project::blueprint_locks(root);
    let tail = crate::toolchain::toolchain_tail(&old);
    if !tail.is_empty() {
        lock_text += &format!("\n{tail}");
    }
    if std::fs::read_to_string(&lock_path).ok().as_deref() != Some(&lock_text) {
        std::fs::write(&lock_path, lock_text).map_err(|_| "cannot write nerva.lock".to_string())?;
    }
    if !blueprints.is_empty() {
        crate::project::set_blueprint_locks(root, &blueprints)?;
    }
    Ok(sums.len())
}

/// Downloads, verifies and writes one package into `dest`; returns the files' checksum (the lock's sha256).
fn install(client: &Client, key: &str, v: &str, locked: Option<&str>, dest: &Path, pin: Option<&semver::Version>) -> Result<String, String> {
    let (files, sum) = download(client, key, v, locked, pin)?;
    for (p, c) in &files {
        let target = dest.join(p);
        std::fs::create_dir_all(target.parent().unwrap_or(dest)).and_then(|_| std::fs::write(&target, c)).map_err(|_| format!("cannot write {}", target.display()))?;
    }
    Ok(sum)
}

/// One version's files, accepted only when the archive's sha256 and the files' checksum match what the registry reports.
fn download(client: &Client, key: &str, v: &str, locked: Option<&str>, pin: Option<&semver::Version>) -> Result<(Vec<(String, String)>, String), String> {
    let r = format!("{key}@{v}");
    let (_, name) = key.split_once('.').unwrap_or((key, ""));
    let meta = client.version(key, v)?;
    let (Some(source), Some(archive_sha)) = (meta["source_sha256"].as_str(), meta["archive_sha256"].as_str()) else {
        return Err(format!("{r}: the registry has no archive for this version"));
    };
    if let Some(l) = locked.filter(|l| *l != source) {
        return Err(format!("{r}: the version changed on the registry (nerva.lock has {l}, the registry has {source}); run `nerva fetch --update` only if you trust it"));
    }
    if meta["withdrawn"] == true {
        eprintln!("warning: {r} is withdrawn");
    }
    let bytes = registry::get_bytes(&format!("{}/versions/{v}/archive", client.url(key)), client.token(key).as_deref()).map_err(|m| format!("{r}: {m}"))?;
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
    Ok((files, sum))
}

/// The highest non-withdrawn version of `owner.name` meeting `req` on the registry `args` name (`--registry=`, else the default),
/// with its verified files: what `nerva new --from` starts from. Returns the version and the files.
/// The newest version of a blueprint (its own kind on the registry, never a dependency) that satisfies `req`.
pub(crate) fn download_matching(args: &[String], key: &str, req: &Req) -> Result<(String, Vec<(String, String)>), String> {
    let mut client = Client::new(args, Path::new("."))?;
    client.kinds.borrow_mut().insert(key.into(), "blueprints");
    let default = client.default.clone();
    client.place(key, &default)?;
    let vs = client.versions_of(key)?;
    let v = semver::pick(std::slice::from_ref(req), &vs).ok_or_else(|| format!("no version of {key} satisfies `{}`; it has {}", req.text, vs.iter().map(|v| v.0.as_str()).collect::<Vec<_>>().join(", ")))?;
    let (files, _) = download(&client, key, &v, None, None)?;
    Ok((v, files))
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

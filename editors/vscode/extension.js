// Go to definition for Nerva: Cmd/Ctrl+click on a name asks `nerva definition <project> <symbol>` where the symbol is declared (own code, packages and std).
const vscode = require("vscode");
const cp = require("child_process");
const fs = require("fs");
const path = require("path");
const os = require("os");

const FN = /^\s*(?:(?:private|protected|override)\s+)*fn\s+(\w+)/;
const OWNER = /^\s*(?:class|usecase|infra|host|composition|contract|type)\s+(\w+)/;

function projectRoot(file) {
  for (let d = path.dirname(file); ; d = path.dirname(d)) {
    if (fs.existsSync(path.join(d, "nerva.toml"))) return d;
    if (path.dirname(d) === d) return path.dirname(file);
  }
}

/** The names to try, most specific first: `Class.fn` with the cursor on `fn`, then the part up to the cursor; `self.f` is `Owner.f`. */
function candidates(lines, line, col) {
  const text = lines[line];
  const re = /[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*/g;
  let m;
  while ((m = re.exec(text)) && !(col >= m.index && col <= m.index + m[0].length));
  if (!m) return [];
  // keep the segments up to and including the one under the cursor
  let end = m.index;
  const parts = [];
  for (const seg of m[0].split(".")) {
    parts.push(seg);
    end += seg.length;
    if (col <= end) break;
    end += 1;
  }
  let owner = null;
  if (parts[0] === "self") {
    for (let l = line; l >= 0 && !owner; l--) owner = (lines[l].match(OWNER) || [])[1] || null;
  }
  const out = [];
  // a bare name may be a parameter or a `let` of the enclosing function: `Owner.fn#name`
  if (parts.length === 1 && parts[0] !== "self") {
    let fn = null;
    let o = null;
    for (let l = line; l >= 0 && !(fn && o); l--) {
      if (!fn) fn = (lines[l].match(FN) || [])[1] || null;
      if (fn && !o) o = (lines[l].match(OWNER) || [])[1] || null;
    }
    if (fn && o) out.push(`${o}.${fn}#${parts[0]}`);
  }
  for (let n = parts.length; n >= 1; n--) {
    let seg = parts.slice(0, n);
    if (seg[0] === "self") {
      if (!owner || seg.length < 2) continue;
      seg = [owner, ...seg.slice(1)];
    }
    out.push(seg.join("."));
  }
  return out;
}

let log = null;

/** The executable: the setting, else ~/.cargo/bin/nerva (VS Code started from the Dock has no shell PATH), else `nerva`. */
function executable() {
  const set = vscode.workspace.getConfiguration("nerva").get("path");
  const cargo = path.join(os.homedir(), ".cargo", "bin", "nerva");
  return set && set !== "nerva" ? set : fs.existsSync(cargo) ? cargo : "nerva";
}

function explain(nerva, root, symbol) {
  return new Promise((resolve) => {
    cp.execFile(nerva, ["definition", root, symbol], { timeout: 15000, maxBuffer: 16 << 20 }, (err, stdout, stderr) => {
      // a name that is not declared is the normal miss of a guess; anything else (no executable, a crash) is worth a line
      if (err && !stdout && !/no declaration named|has no source file/.test(stderr || "")) log.appendLine(`${nerva} definition ${symbol}: ${err.message}`);
      try {
        const r = JSON.parse(stdout).result;
        resolve(r && r.file ? r : null);
      } catch (e) {
        resolve(null);
      }
    });
  });
}

/** `fills site.routes`: the slot id is `<blueprint>.<snake_case class>` of a class named in `[blueprint] slots` of that blueprint (its nerva.toml when nerva.lock names a folder, else the kept .nerva/blueprints/<name>/BLUEPRINT.json). */
function slotLocation(doc, pos, root) {
  const line = doc.lineAt(pos.line).text;
  const m = /\bfills\s+(\w+)\.(\w+)/.exec(line);
  if (!m || pos.character < m.index + 5 || pos.character > m.index + m[0].length) return null;
  const lockFile = path.join(root, "nerva.lock");
  const lock = fs.existsSync(lockFile) ? fs.readFileSync(lockFile, "utf8") : "";
  const block = lock.split("[[blueprint]]").slice(1).find((b) => (/^name\s*=\s*"([^"]+)"/m.exec(b) || [])[1] === m[1]);
  const source = block && (/^source\s*=\s*"([^"]+)"/m.exec(block) || [])[1];
  const file = source ? path.join(root, source, "nerva.toml") : path.join(root, ".nerva", "blueprints", m[1], "BLUEPRINT.json");
  if (!fs.existsSync(file)) return null;
  const json = file.endsWith(".json");
  const lines = fs.readFileSync(file, "utf8").split(/\r?\n/);
  const snake = (n) => n.replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();
  for (let i = 0; i < lines.length; i++) {
    for (const q of lines[i].matchAll(/"([A-Za-z_]\w*)"/g)) {
      if (snake(q[1]) === m[2] && (json ? /"class"\s*:\s*"[^"]*$/.test(lines[i].slice(0, q.index + 1)) : /\b(class|usecase|contract)\s*=\s*"[^"]*$/.test(lines[i].slice(0, q.index + 1)))) {
        return { cls: q[1], location: new vscode.Location(vscode.Uri.file(file), new vscode.Position(i, q.index + 1)) };
      }
    }
  }
  return null;
}

/** Where a class is called from, outside its own file and the tests. */
function usesOf(nerva, root, cls) {
  return new Promise((resolve) => {
    cp.execFile(nerva, ["explain", root, cls, "--refs", "--format=json"], { timeout: 15000, maxBuffer: 16 << 20 }, (err, stdout) => {
      try {
        const refs = JSON.parse(stdout).result.references;
        const own = refs.find((r) => r.kind === "declaration");
        resolve(refs.filter((r) => r.kind === "call" && !r.file.startsWith("tests/") && (!own || r.file !== own.file))
          .map((r) => new vscode.Location(vscode.Uri.file(path.join(root, r.file)), new vscode.Position(r.line - 1, r.col - 1))));
      } catch (e) {
        resolve([]);
      }
    });
  });
}

function activate(context) {
  log = vscode.window.createOutputChannel("Nerva");
  context.subscriptions.push(log);
  const provider = {
    async provideDefinition(doc, pos) {
      const nerva = executable();
      const root = projectRoot(doc.uri.fsPath);
      const slot = slotLocation(doc, pos, root);
      if (slot) {
        // the code that uses the slot (calls outside tests) if there is any, else the slot's entry in nerva.toml
        const nerva = executable();
        const uses = await usesOf(nerva, root, slot.cls);
        return uses.length ? uses : slot.location;
      }
      for (const sym of candidates(doc.getText().split(/\r?\n/), pos.line, pos.character)) {
        const r = await explain(nerva, root, sym);
        if (r) return new vscode.Location(vscode.Uri.file(r.file), new vscode.Position(Math.max(r.line - 1, 0), Math.max(r.col - 1, 0)));
      }
      return null;
    },
  };
  context.subscriptions.push(vscode.languages.registerDefinitionProvider({ language: "nerva" }, provider));
}

module.exports = { activate, deactivate() {}, candidates };

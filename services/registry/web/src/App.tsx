import { Link, Route, Routes, useNavigate } from "react-router-dom";
import { Box } from "lucide-react";
import { isLocal } from "./api";
import { useAuth } from "./auth";
import { Button } from "./components/ui";
import { linkClass } from "./ui";
import { Account } from "./pages/Account";
import { Home } from "./pages/Home";
import { Item } from "./pages/Item";
import { Limits } from "./pages/Limits";
import { Login } from "./pages/Login";
import { Search } from "./pages/Search";
import { Settings } from "./pages/Settings";

export function App() {
  const { me, logout } = useAuth();
  const go = useNavigate();
  const mine = me?.accounts.find((a) => a.kind === "person");
  return (
    <>
      <header className="sticky top-0 z-10 border-b border-border bg-background/80 backdrop-blur">
        <nav aria-label="Main" className="mx-auto flex h-14 max-w-4xl items-center gap-5 px-6 text-sm">
          <Link to="/" className="mr-auto flex items-center gap-2 text-base font-semibold tracking-tight"><Box className="size-5 text-primary" aria-hidden />Registry</Link>
          {me ? (
            <>
              {mine && <Link to={`/${mine.handle}`} className={linkClass}>My packages</Link>}
              <Link to="/settings" className={linkClass}>Settings</Link>
              {isLocal() ? <span className="rounded-md bg-muted px-2 py-1 text-xs text-muted-foreground">Local mode</span>
                : <Button variant="outline" size="sm" onClick={() => void logout().then(() => go("/"))}>Log out</Button>}
            </>
          ) : (
            <Link to="/login" className="inline-flex h-8 items-center rounded-md bg-primary px-3 text-xs font-medium text-primary-foreground hover:opacity-90">Sign in</Link>
          )}
        </nav>
      </header>
      <main className="mx-auto max-w-4xl px-6 py-10">
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/login" element={<Login />} />
          <Route path="/limits" element={<Limits />} />
          <Route path="/settings" element={<Settings />} />
          <Route path="/search/:term" element={<Search />} />
          <Route path="/:handle" element={<Account />} />
          <Route path="/:handle/contracts/:name/*" element={<Item kind="contract" />} />
          <Route path="/:handle/packages/:name/*" element={<Item kind="package" />} />
          <Route path="/:handle/blueprints/:name/*" element={<Item kind="blueprint" />} />
          <Route path="*" element={<p role="alert">Page not found.</p>} />
        </Routes>
      </main>
      <footer className="mx-auto max-w-4xl px-6 pb-10 text-xs text-muted-foreground">
        Experimental registry: usage is limited and data may be reset. <Link to="/limits" className={linkClass}>See the limits</Link>.
      </footer>
    </>
  );
}

import { Link, Route, Routes, useNavigate } from "react-router-dom";
import { Box } from "lucide-react";
import { useAuth } from "./auth";
import { Button } from "./components/ui";
import { linkClass } from "./ui";
import { Account } from "./pages/Account";
import { Dashboard } from "./pages/Dashboard";
import { Home } from "./pages/Home";
import { Item } from "./pages/Item";
import { Login } from "./pages/Login";
import { Publish } from "./pages/Publish";
import { Search } from "./pages/Search";
import { Signup } from "./pages/Signup";

export function App() {
  const { me, logout } = useAuth();
  const go = useNavigate();
  return (
    <>
      <header className="sticky top-0 z-10 border-b border-border bg-background/80 backdrop-blur">
        <nav aria-label="Main" className="mx-auto flex h-14 max-w-4xl items-center gap-5 px-6 text-sm">
          <Link to="/" className="mr-auto flex items-center gap-2 text-base font-semibold tracking-tight"><Box className="size-5 text-primary" aria-hidden />Registry</Link>
          {me ? (
            <>
              <Link to="/dashboard" className={linkClass}>Dashboard</Link>
              <Link to="/publish" className={linkClass}>Publish</Link>
              <Button variant="outline" size="sm" onClick={() => void logout().then(() => go("/"))}>Log out</Button>
            </>
          ) : (
            <>
              <Link to="/login" className={linkClass}>Log in</Link>
              <Link to="/signup" className="inline-flex h-8 items-center rounded-md bg-primary px-3 text-xs font-medium text-primary-foreground hover:opacity-90">Sign up</Link>
            </>
          )}
        </nav>
      </header>
      <main className="mx-auto max-w-4xl px-6 py-10">
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/login" element={<Login />} />
          <Route path="/signup" element={<Signup />} />
          <Route path="/dashboard" element={<Dashboard />} />
          <Route path="/publish" element={<Publish />} />
          <Route path="/search/:term" element={<Search />} />
          <Route path="/:handle" element={<Account />} />
          <Route path="/:handle/contracts/:name" element={<Item kind="contract" />} />
          <Route path="/:handle/packages/:name" element={<Item kind="package" />} />
          <Route path="*" element={<p role="alert">Page not found.</p>} />
        </Routes>
      </main>
    </>
  );
}

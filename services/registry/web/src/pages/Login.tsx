import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Link } from "react-router-dom";
import { isLocal } from "../api";
import { useAuth } from "../auth";
import { Card } from "../components/ui";
import { ErrorMsg, linkClass } from "../ui";

interface GoogleId {
  initialize(o: { client_id: string; callback(r: { credential: string }): void; use_fedcm_for_prompt?: boolean }): void;
  renderButton(el: HTMLElement, o: { theme: string; size: string; text: string; shape: string; width: number }): void;
}
declare global { interface Window { google?: { accounts: { id: GoogleId } } } }

const SCRIPT = "https://accounts.google.com/gsi/client";

// Loads Google's sign-in script once; resolves when `window.google` is there.
function loadGoogle(): Promise<GoogleId> {
  return new Promise((resolve, reject) => {
    if (window.google) return resolve(window.google.accounts.id);
    const s = document.createElement("script");
    s.src = SCRIPT; s.async = true;
    s.onload = () => (window.google ? resolve(window.google.accounts.id) : reject(new Error("Google sign-in did not load")));
    s.onerror = () => reject(new Error("Cannot load Google sign-in"));
    document.head.appendChild(s);
  });
}

export function Login() {
  const { me, signInWithGoogle } = useAuth();
  const go = useNavigate();
  const button = useRef<HTMLDivElement>(null);
  const [error, setError] = useState<unknown>();
  // Latest handlers, so the effect below runs once per client id and does not re-initialise Google on every render.
  const latest = useRef({ signInWithGoogle, go });
  latest.current = { signInWithGoogle, go };
  const clientId = import.meta.env.VITE_GOOGLE_CLIENT_ID as string | undefined;

  useEffect(() => {
    if (isLocal()) return; // no Google in local mode
    if (!clientId) { setError(new Error("Sign-in is not configured: VITE_GOOGLE_CLIENT_ID is not set")); return; }
    let live = true;
    loadGoogle().then((g) => {
      if (!live || !button.current) return;
      // The credential is a signed token for this client id; the server checks it, so nothing here is trusted.
      g.initialize({ client_id: clientId, callback: (r) => { latest.current.signInWithGoogle(r.credential).then(() => latest.current.go("/"), setError); } });
      g.renderButton(button.current, { theme: "outline", size: "large", text: "signin_with", shape: "rectangular", width: 280 });
    }, setError);
    return () => { live = false; };
  }, [clientId]);

  if (isLocal()) {
    return (
      <section className="mx-auto mt-8 max-w-sm">
        <Card>
          <h1 className="mb-2 text-xl font-semibold tracking-tight">Local mode</h1>
          <p className="mb-4 text-sm text-muted-foreground">
            {me ? <>You are signed in as <strong>{me.email}</strong>.</> : "There is nothing to sign in to here: the API acts as the user `local` for every request."}
          </p>
          {me ? <Link to="/settings" className={linkClass}>Go to settings</Link> : <ErrorMsg error={new Error("The API is not in local mode: start it with REGISTRY_LOCAL_MODE=true")} />}
        </Card>
      </section>
    );
  }
  return (
    <section className="mx-auto mt-8 max-w-sm">
      <Card>
        <h1 className="mb-2 text-xl font-semibold tracking-tight">Sign in</h1>
        <p className="mb-5 text-sm text-muted-foreground">The registry uses your Google account. An account is created the first time you sign in.</p>
        <div ref={button} className="flex justify-center" />
        <ErrorMsg error={error} />
      </Card>
    </section>
  );
}

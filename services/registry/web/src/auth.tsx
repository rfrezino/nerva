import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { api, isLocal, store, type Me } from "./api";

interface AuthState {
  me: Me | null;
  loading: boolean;
  signInWithGoogle(credential: string): Promise<void>;
  logout(): Promise<void>;
  refresh(): Promise<void>;
}

const Ctx = createContext<AuthState | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [me, setMe] = useState<Me | null>(null);
  const [loading, setLoading] = useState(Boolean(store.token) || isLocal());

  const refresh = useCallback(async () => {
    if (!store.token && !isLocal()) { setMe(null); setLoading(false); return; }
    // In local mode the API answers a request without a token as the user `local`; if it does not, nobody is signed in.
    try { setMe(await api.me()); } catch { store.clear(); setMe(null); }
    setLoading(false);
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);

  const value: AuthState = {
    me, loading, refresh,
    async signInWithGoogle(credential) { const s = await api.googleSignIn(credential); store.set(s.token, s.id); await refresh(); },
    async logout() {
      // Revoke the session token on the server, then forget it even if that call fails.
      try { if (store.tokenId) await api.revokeToken(store.tokenId); } catch { /* already gone */ }
      store.clear();
      setMe(null);
    },
  };
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useAuth(): AuthState {
  const v = useContext(Ctx);
  if (!v) throw new Error("useAuth needs an AuthProvider");
  return v;
}

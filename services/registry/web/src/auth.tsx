import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { api, store, type Me } from "./api";

interface AuthState {
  me: Me | null;
  loading: boolean;
  login(email: string, password: string): Promise<void>;
  signup(handle: string, email: string, password: string): Promise<void>;
  logout(): Promise<void>;
  refresh(): Promise<void>;
}

const Ctx = createContext<AuthState | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [me, setMe] = useState<Me | null>(null);
  const [loading, setLoading] = useState(Boolean(store.token));

  const refresh = useCallback(async () => {
    if (!store.token) { setMe(null); setLoading(false); return; }
    try { setMe(await api.me()); } catch { store.clear(); setMe(null); }
    setLoading(false);
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);

  const value: AuthState = {
    me, loading, refresh,
    async login(email, password) { const s = await api.login({ email, password }); store.set(s.token, s.id); await refresh(); },
    async signup(handle, email, password) { const s = await api.signup({ handle, email, password }); store.set(s.token, s.id); await refresh(); },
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

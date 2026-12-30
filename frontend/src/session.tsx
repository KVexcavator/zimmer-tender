import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { api, onSessionEvent, refreshSession, setAccessToken } from './api';
import type { Me } from './api';

export type Session = {
  me: Me | null;
  loading: boolean;
  /** Пользователь вышел сам: следующий вошедший не должен попасть на его страницу. */
  loggedOut: boolean;
  /** Перечитывает пользователя после входа или смены пароля. */
  reload: () => Promise<void>;
  logout: () => Promise<void>;
};

export const SessionContext = createContext<Session | null>(null);

export function useSession(): Session {
  const session = useContext(SessionContext);
  if (!session) throw new Error('useSession вызван вне SessionProvider');
  return session;
}

export function SessionProvider({ children }: { children: ReactNode }) {
  const [me, setMe] = useState<Me | null>(null);
  const [loading, setLoading] = useState(true);
  const [loggedOut, setLoggedOut] = useState(false);

  const reload = useCallback(async () => {
    const result = await api<Me>('/api/auth/me');
    // Сбой сети или сервера не повод выбрасывать пользователя.
    setMe((current) => (result.ok ? result.body : result.status === 401 ? null : current));
    setLoggedOut(false);
  }, []);

  const logout = useCallback(async () => {
    await api('/api/auth/logout', { method: 'POST' });
    setAccessToken(null);
    setLoggedOut(true);
    setMe(null);
  }, []);

  useEffect(() => {
    (async () => {
      if (await refreshSession() === 'ok') await reload();
      setLoading(false);
    })();
  }, [reload]);

  useEffect(() => onSessionEvent({
    // Администратор мог сбросить пароль, пока страница открыта.
    passwordChangeRequired: () => setMe((current) => current && { ...current, must_change_password: true }),
    expired: () => setMe(null),
  }), []);

  const session = useMemo(() => ({ me, loading, loggedOut, reload, logout }), [me, loading, loggedOut, reload, logout]);
  return <SessionContext value={session}>{children}</SessionContext>;
}

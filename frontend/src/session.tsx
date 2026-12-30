import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { api, onSessionEvent, refreshSession, setAccessToken } from './api';
import type { ApiResult, Me } from './api';
import type { AppError } from './errors/appError';

export type Session = {
  me: Me | null;
  loading: boolean;
  /** Сервис не ответил при открытии сайта: вошёл ли пользователь, неизвестно. */
  startError: AppError | null;
  /** Проверяет сессию заново после `startError`. */
  connect: () => Promise<void>;
  /** Пользователь вышел сам: следующий вошедший не должен попасть на его страницу. */
  loggedOut: boolean;
  /** Перечитывает пользователя после входа или смены пароля. Возвращает сбой, если он был. */
  reload: () => Promise<AppError | null>;
  /** Выходит, только если сервер завершил сессии, иначе пользователь остаётся в системе. */
  logout: () => Promise<ApiResult<unknown>>;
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
  const [startError, setStartError] = useState<AppError | null>(null);
  const [loggedOut, setLoggedOut] = useState(false);

  const reload = useCallback(async () => {
    const result = await api<Me>('/api/auth/me');
    // Сбой сети или сервера не повод выбрасывать пользователя.
    setMe((current) => (result.ok ? result.body : result.status === 401 ? null : current));
    setLoggedOut(false);
    return result.ok || result.status === 401 ? null : result.error;
  }, []);

  const logout = useCallback(async () => {
    const result = await api('/api/auth/logout', { method: 'POST' });
    if (result.ok || result.status === 401) {
      setAccessToken(null);
      setLoggedOut(true);
      setMe(null);
    }
    return result;
  }, []);

  const connect = useCallback(async () => {
    setLoading(true);
    const result = await refreshSession();
    if (result === 'ok') setStartError(await reload());
    else setStartError(result === 'expired' ? null : result);
    setLoading(false);
  }, [reload]);

  useEffect(() => { connect(); }, [connect]);

  useEffect(() => onSessionEvent({
    // Администратор мог сбросить пароль, пока страница открыта.
    passwordChangeRequired: () => setMe((current) => current && { ...current, must_change_password: true }),
    expired: () => setMe(null),
  }), []);

  const session = useMemo(() => ({ me, loading, startError, connect, loggedOut, reload, logout }), [me, loading, startError, connect, loggedOut, reload, logout]);
  return <SessionContext value={session}>{children}</SessionContext>;
}

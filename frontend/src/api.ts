import { clientError, serverError } from './errors/appError';
import type { AppError } from './errors/appError';

export type Me = {
  id: number;
  email: string;
  full_name: string;
  role: 'admin' | 'manager' | 'expert' | 'approver' | 'supplier';
  must_change_password: boolean;
};

let accessToken: string | null = null;
let refreshing: Promise<RefreshResult> | null = null;

/** `expired`: сервер отказал, нужен вход. `failed`: сервер не ответил, сессия могла уцелеть. */
type RefreshResult = 'ok' | 'expired' | 'failed';

type SessionListener = { passwordChangeRequired: () => void; expired: () => void };
let sessionListener: SessionListener | null = null;

/** Сообщает о требовании сменить пароль и о конце сессии. Возвращает отписку. */
export function onSessionEvent(listener: SessionListener): () => void {
  sessionListener = listener;
  return () => { if (sessionListener === listener) sessionListener = null; };
}

export function setAccessToken(token: string | null) {
  accessToken = token;
}

async function exchange(): Promise<RefreshResult> {
  try {
    // Без предела зависший запрос держал бы блокировку для всех вкладок.
    const response = await fetch('/api/auth/refresh', { method: 'POST', credentials: 'include', signal: AbortSignal.timeout(15_000) });
    if (response.status === 401) {
      accessToken = null;
      return 'expired';
    }
    if (!response.ok) return 'failed';
    accessToken = (await response.json()).access_token;
    return 'ok';
  } catch {
    return 'failed';
  }
}

/**
 * Refresh-токен одноразовый, а cookie общая для вкладок: два обмена сразу сервер примет за кражу.
 * Вкладки ждут друг друга на блокировке, запросы одной вкладки делят один обмен.
 * По HTTP вне localhost блокировок в браузере нет, остаётся защита внутри вкладки.
 */
export function refreshSession(): Promise<RefreshResult> {
  const locks = globalThis.navigator?.locks;
  refreshing ??= (locks ? locks.request('auth-refresh', exchange) : exchange())
    .finally(() => { refreshing = null; });
  return refreshing;
}

function send(path: string, options: RequestInit): Promise<Response> {
  const headers = new Headers(options.headers);
  if (accessToken) headers.set('Authorization', `Bearer ${accessToken}`);
  if (options.body) headers.set('Content-Type', 'application/json');
  return fetch(path, { ...options, headers, credentials: 'include' });
}

export type ApiResult<T> =
  | { ok: true; status: number; body: T }
  | { ok: false; status: number; error: AppError };

export async function api<T>(path: string, options: RequestInit = {}, retry = true): Promise<ApiResult<T>> {
  let response: Response;
  try {
    const usedToken = accessToken;
    response = await send(path, options);
    if (response.status === 401 && retry) {
      // Пока ответ шёл, токен мог обновить соседний запрос.
      const renewed = accessToken !== null && accessToken !== usedToken;
      const result = renewed ? 'ok' : await refreshSession();
      if (result === 'ok') response = await send(path, options);
      if (result === 'expired') sessionListener?.expired();
      // Сессия могла уцелеть, поэтому это сбой сервиса, а не конец сессии.
      if (result === 'failed') return { ok: false, status: 503, error: serverError(503, null) };
    }
  } catch {
    return { ok: false, status: 0, error: clientError('NETWORK_ERROR') };
  }

  const { ok, status } = response;
  let body: unknown;
  try { body = await response.json(); } catch { body = undefined; }
  if (ok && body !== undefined) return { ok, status, body: body as T };

  const error = serverError(status, body);
  if (error.code === 'PASSWORD_CHANGE_REQUIRED') sessionListener?.passwordChangeRequired();
  return { ok: false, status, error };
}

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

export type ApiResult<T> = { ok: boolean; status: number; body: T | null };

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
    }
  } catch {
    return { ok: false, status: 0, body: null };
  }

  let body: T | null = null;
  try { body = await response.json(); } catch { body = null; }
  if (response.status === 403 && (body as { code?: string } | null)?.code === 'PASSWORD_CHANGE_REQUIRED') {
    sessionListener?.passwordChangeRequired();
  }
  return { ok: response.ok, status: response.status, body };
}

export function errorMessage(result: { body: unknown }): string {
  return (result.body as { message?: string } | null)?.message || 'Сервер недоступен, попробуйте ещё раз';
}

export type FieldErrors = Partial<Record<string, string>>;

/** Ошибки полей из ответа сервера: `{ bin: 'БИН должен содержать 12 цифр' }`. */
export function fieldErrors(result: { body: unknown }): FieldErrors {
  return (result.body as { fields?: FieldErrors } | null)?.fields ?? {};
}

/** Свойства TextField для показа ошибки поля вместо обычной подсказки. */
export function fieldProps(errors: FieldErrors, name: string, hint?: string) {
  return { error: name in errors, helperText: errors[name] ?? hint };
}

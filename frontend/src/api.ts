export type Me = {
  id: number;
  email: string;
  full_name: string;
  role: 'admin' | 'manager' | 'expert' | 'approver' | 'supplier';
  must_change_password: boolean;
};

let accessToken: string | null = null;
let passwordChangeListener: (() => void) | null = null;

/** Сообщает, что сервер требует сменить пароль. Возвращает отписку. */
export function onPasswordChangeRequired(listener: () => void): () => void {
  passwordChangeListener = listener;
  return () => { if (passwordChangeListener === listener) passwordChangeListener = null; };
}

export function setAccessToken(token: string | null) {
  accessToken = token;
}

export async function refreshSession(): Promise<string | null> {
  try {
    const response = await fetch('/api/auth/refresh', { method: 'POST', credentials: 'include' });
    if (!response.ok) return null;
    const body = await response.json();
    accessToken = body.access_token;
    return accessToken;
  } catch {
    return null;
  }
}

export async function api<T>(path: string, options: RequestInit = {}, retry = true): Promise<{ ok: boolean; status: number; body: T | null }> {
  const headers = new Headers(options.headers);
  if (accessToken) headers.set('Authorization', `Bearer ${accessToken}`);
  if (options.body) headers.set('Content-Type', 'application/json');

  let response = await fetch(path, { ...options, headers, credentials: 'include' });
  if (response.status === 401 && retry) {
    await refreshSession();
    const retryHeaders = new Headers(options.headers);
    if (accessToken) retryHeaders.set('Authorization', `Bearer ${accessToken}`);
    if (options.body) retryHeaders.set('Content-Type', 'application/json');
    response = await fetch(path, { ...options, headers: retryHeaders, credentials: 'include' });
  }

  let body: T | null = null;
  try { body = await response.json(); } catch { body = null; }
  if (response.status === 403 && (body as { code?: string } | null)?.code === 'PASSWORD_CHANGE_REQUIRED') {
    passwordChangeListener?.();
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

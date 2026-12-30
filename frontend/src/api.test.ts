import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

type Api = typeof import('./api');

let client: Api;
let calls: { path: string; token: string | null }[];
/** Действующий access-токен на «сервере». Обмен выдаёт следующий. */
let valid: number;
let refreshStatus: number;

const count = (path: string) => calls.filter((call) => call.path === path).length;

beforeEach(async () => {
  vi.resetModules();
  client = await import('./api');
  calls = [];
  valid = 1;
  refreshStatus = 200;
  vi.stubGlobal('fetch', async (path: string, options: RequestInit) => {
    const token = new Headers(options.headers).get('Authorization');
    calls.push({ path, token });
    await new Promise((resolve) => setTimeout(resolve, 5));
    if (path === '/api/auth/refresh') {
      if (refreshStatus === 0) throw new TypeError('network');
      if (refreshStatus !== 200) return Response.json({}, { status: refreshStatus });
      valid += 1;
      return Response.json({ access_token: `t${valid}` });
    }
    if (path === '/always401') return Response.json({}, { status: 401 });
    return token === `Bearer t${valid}` ? Response.json({ path }) : Response.json({}, { status: 401 });
  });
  client.setAccessToken('old');
});

afterEach(() => vi.unstubAllGlobals());

function listen() {
  const listener = { passwordChangeRequired: vi.fn(), expired: vi.fn() };
  client.onSessionEvent(listener);
  return listener;
}

describe('обновление сессии', () => {
  it('параллельные 401 ждут один общий обмен', async () => {
    const results = await Promise.all(['/a', '/b', '/c'].map((path) => client.api(path)));
    expect(results.map((result) => result.status)).toEqual([200, 200, 200]);
    expect(count('/api/auth/refresh')).toBe(1);
  });

  it('опоздавший 401 берёт уже обновлённый токен', async () => {
    const original = globalThis.fetch;
    vi.stubGlobal('fetch', async (path: string, options: RequestInit) => {
      const response = await original(path, options);
      if (path === '/slow' && response.status === 401) await new Promise((resolve) => setTimeout(resolve, 60));
      return response;
    });
    const results = await Promise.all([client.api('/slow'), client.api('/fast')]);
    expect(results.map((result) => result.status)).toEqual([200, 200]);
    expect(count('/api/auth/refresh')).toBe(1);
  });

  it('исходный запрос повторяется не больше одного раза', async () => {
    const result = await client.api('/always401');
    expect(result.status).toBe(401);
    expect(count('/always401')).toBe(2);
    expect(count('/api/auth/refresh')).toBe(1);
  });

  it('отказ в обмене завершает сессию без повтора', async () => {
    refreshStatus = 401;
    const listener = listen();
    expect((await client.api('/a')).status).toBe(401);
    expect(count('/a')).toBe(1);
    expect(listener.expired).toHaveBeenCalledTimes(1);
  });

  it.each([[500, 'INTERNAL_ERROR'], [503, 'SERVICE_UNAVAILABLE'], [0, 'NETWORK_ERROR']])('сбой сервера (%s) не завершает сессию', async (status, code) => {
    refreshStatus = status;
    const listener = listen();
    expect(await client.api('/a')).toMatchObject({ ok: false, error: { code, request: 'POST /api/auth/refresh' } });
    expect(count('/a')).toBe(1);
    expect(listener.expired).not.toHaveBeenCalled();
  });

  it('следующий обмен возможен после неудачи', async () => {
    refreshStatus = 500;
    await client.api('/a');
    refreshStatus = 200;
    expect((await client.api('/a')).status).toBe(200);
  });

  it('вход и регистрация обмен не запускают', async () => {
    await client.api('/always401', {}, false);
    expect(count('/api/auth/refresh')).toBe(0);
  });

  it('обмен идёт под общей блокировкой вкладок', async () => {
    const request = vi.fn((_name: string, run: () => Promise<unknown>) => run());
    vi.stubGlobal('navigator', { locks: { request } });
    await Promise.all([client.api('/a'), client.api('/b')]);
    expect(request.mock.calls.map(([name]) => name)).toEqual(['auth-refresh']);
    expect(count('/api/auth/refresh')).toBe(1);
  });
});

it('недоступный сервер возвращает ошибку, а не исключение', async () => {
  vi.stubGlobal('fetch', async () => { throw new TypeError('network'); });
  const result = await client.api('/a');
  expect(result).toMatchObject({ ok: false, status: 0, error: { code: 'NETWORK_ERROR', request: 'GET /a' } });
});

it('успех без JSON считается ошибкой', async () => {
  vi.stubGlobal('fetch', async () => new Response('<html>', { status: 200 }));
  expect(await client.api('/a')).toMatchObject({ ok: false, error: { code: 'INTERNAL_ERROR' } });
});

it('требование сменить пароль доходит до сессии', async () => {
  const listener = listen();
  vi.stubGlobal('fetch', async () => Response.json({ code: 'PASSWORD_CHANGE_REQUIRED' }, { status: 403 }));
  await client.api('/a');
  expect(listener.passwordChangeRequired).toHaveBeenCalledTimes(1);
});

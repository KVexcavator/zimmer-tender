import { afterEach, expect, it, vi } from 'vitest';
import { loadHealth, partsOf, partsOfHealth } from './system';
import type { Part, SystemStatus } from './system';

const system: SystemStatus = {
  app_version: '0.1.0', db_version: '18.1', storage_ok: true, scheduler_ok: true,
  scheduler_seen_at: '2026-12-31T10:00:00+00:00', failures_last_day: 0,
};
const state = (parts: Part[]) => Object.fromEntries(parts.map((part) => [part.service, part.ok]));

afterEach(() => vi.unstubAllGlobals());

it('красным показано только то, что сломалось', () => {
  expect(state(partsOf(system))).toEqual({ api: true, db: true, s3: true, scheduler: true });
  expect(state(partsOf({ ...system, storage_ok: false }))).toEqual({ api: true, db: true, s3: false, scheduler: true });
  expect(state(partsOf({ ...system, scheduler_ok: false }))).toEqual({ api: true, db: true, s3: true, scheduler: false });
  expect(partsOf(system)[3].note).toBe('Последняя отметка 31.12.2026, 15:00:00');
  expect(partsOf({ ...system, scheduler_seen_at: null })[3].note).toBe('Ещё ни разу не отметился');
});

it('без базы известное отделено от неизвестного', () => {
  expect(state(partsOfHealth({ api: 'ok', db: 'error', s3: 'ok' }))).toEqual({ api: true, db: false, s3: true, scheduler: null });
  expect(state(partsOfHealth(null))).toEqual({ api: false, db: null, s3: null, scheduler: null });
});

it('ответ 503 читается, чужой ответ и обрыв значат, что сервер не отвечает', async () => {
  const answer = (body: string, status: number) => vi.stubGlobal('fetch', async () => new Response(body, { status }));
  answer('{"api":"ok","db":"error","s3":"ok"}', 503);
  expect(await loadHealth()).toEqual({ api: 'ok', db: 'error', s3: 'ok' });
  answer('<html>502</html>', 502);
  expect(await loadHealth()).toBeNull();
  answer('null', 200);
  expect(await loadHealth()).toBeNull();
  vi.stubGlobal('fetch', async () => { throw new TypeError('нет сети'); });
  expect(await loadHealth()).toBeNull();
});

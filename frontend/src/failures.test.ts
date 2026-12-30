import { expect, it } from 'vitest';
import { SERVER_TEXTS } from './errors/texts';
import { FAILURE_CODES, NO_FILTER, SOURCES, failureReport, failuresPath } from './failures';

type Schema = { components: { schemas: { ErrorSource: { enum: string[] } } } };

const files = import.meta.glob<Schema>('../../docs/openapi.json', { eager: true, import: 'default' });
const { schemas } = Object.values(files)[0].components;

it('источники и коды совпадают с сервером', () => {
  expect(Object.keys(SOURCES).sort()).toEqual([...schemas.ErrorSource.enum].sort());
  for (const code of Object.keys(FAILURE_CODES)) expect(Object.keys(SERVER_TEXTS)).toContain(code);
});

it('номер уходит на сервер, только когда набран целиком', () => {
  expect(failuresPath(NO_FILTER)).toBe('/api/admin/errors');
  expect(failuresPath({ ...NO_FILTER, request: '7f3a' })).toBe('/api/admin/errors');
  expect(failuresPath({ ...NO_FILTER, request: ' 7F3A9C21 ', source: 'api', code: 'INTERNAL_ERROR', from: '2026-03-01' }))
    .toBe('/api/admin/errors?request_id=7f3a9c21&source=api&code=INTERNAL_ERROR&from=2026-03-01');
});

it('отчёт для разработчика не содержит имени и почты', () => {
  const failure = {
    id: 1, request_id: '7f3a9c21', occurred_at: '2026-03-10T19:00:00+00:00', source: 'api', code: 'INTERNAL_ERROR',
    method: 'GET', path: '/api/suppliers', user_id: 5, user_name: 'Иван', user_email: 'ivan@example.kz', cause: 'нет таблицы', app_version: '0.1.0',
  };
  const report = failureReport(failure);
  for (const part of ['7f3a9c21', 'GET /api/suppliers', '№5', 'Причина: нет таблицы']) expect(report).toContain(part);
  expect(report).not.toMatch(/Иван|ivan@/);
  expect(failureReport({ ...failure, method: null, path: null, user_id: null })).not.toMatch(/Адрес|Пользователь|null/);
});

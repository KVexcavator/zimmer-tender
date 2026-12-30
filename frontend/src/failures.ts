import { setPeriod } from './time';

export type Failure = {
  id: number;
  request_id: string;
  occurred_at: string;
  source: string;
  code: string;
  method: string | null;
  path: string | null;
  user_id: number | null;
  user_name: string | null;
  user_email: string | null;
  cause: string;
  app_version: string;
};

/** Где случился сбой. Тест сверяет список с docs/openapi.json. */
export const SOURCES: Record<string, string> = { api: 'API', scheduler: 'Планировщик' };

/** Только эти коды попадают в журнал сбоев. */
export const FAILURE_CODES: Record<string, string> = {
  INTERNAL_ERROR: 'Поломка на сервере',
  SERVICE_UNAVAILABLE: 'База или хранилище недоступны',
};

export type FailureFilter = { request: string; source: string; code: string; from: string; to: string };

export const NO_FILTER: FailureFilter = { request: '', source: '', code: '', from: '', to: '' };

/** Номер обращения без лишних пробелов или `null`, если он набран не полностью. */
export function requestNumber(text: string): string | null {
  const number = text.trim().toLowerCase();
  return /^[0-9a-f]{8}$/.test(number) ? number : null;
}

export function failuresPath(filter: FailureFilter): string {
  const query = new URLSearchParams();
  const number = requestNumber(filter.request);
  if (number) query.set('request_id', number);
  if (filter.source) query.set('source', filter.source);
  if (filter.code) query.set('code', filter.code);
  setPeriod(query, filter);
  return query.size ? `/api/admin/errors?${query}` : '/api/admin/errors';
}

/** Всё о сбое одним текстом, чтобы отправить разработчику. Время в UTC, как в выводе контейнера. */
export function failureReport(failure: Failure): string {
  return [
    `Номер обращения: ${failure.request_id}`,
    `Время: ${failure.occurred_at}`,
    `Источник: ${failure.source}, версия ${failure.app_version}`,
    `Код: ${failure.code}`,
    ...(failure.path ? [`Адрес: ${failure.method} ${failure.path}`] : []),
    ...(failure.user_id !== null ? [`Пользователь: №${failure.user_id}`] : []),
    `Причина: ${failure.cause}`,
  ].join('\n');
}

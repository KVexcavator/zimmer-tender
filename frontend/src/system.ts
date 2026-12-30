import { formatTime } from './time';

/** Ответ `/api/admin/system`. */
export type SystemStatus = {
  app_version: string;
  db_version: string;
  storage_ok: boolean;
  scheduler_ok: boolean;
  scheduler_seen_at: string | null;
  failures_last_day: number;
};

/** Ответ `/api/health`: открыт всем, поэтому работает и без базы. */
export type Health = { api: string; db: string; s3: string };

export type Part = {
  title: string;
  /** `null`: проверить нельзя. */
  ok: boolean | null;
  note: string;
  /** Имя контейнера, чтобы подсказать команды. */
  service: string;
};

export function partsOf(system: SystemStatus): Part[] {
  const seen = system.scheduler_seen_at;
  return [
    { title: 'Сервер', ok: true, note: `Версия ${system.app_version}`, service: 'api' },
    { title: 'База данных', ok: true, note: `PostgreSQL ${system.db_version}`, service: 'db' },
    { title: 'Хранилище файлов', ok: system.storage_ok, note: system.storage_ok ? 'Файлы доступны' : 'Файлы нельзя загрузить и скачать', service: 's3' },
    { title: 'Планировщик', ok: system.scheduler_ok, note: seen ? `Последняя отметка ${formatTime(seen)}` : 'Ещё ни разу не отметился', service: 'scheduler' },
  ];
}

/** Когда подробного ответа нет. `null`: не ответил и сам сервер. */
export function partsOfHealth(health: Health | null): Part[] {
  const unknown = 'Проверить нельзя';
  if (!health) {
    return [
      { title: 'Сервер', ok: false, note: 'Не отвечает', service: 'api' },
      { title: 'База данных', ok: null, note: unknown, service: 'db' },
      { title: 'Хранилище файлов', ok: null, note: unknown, service: 's3' },
      { title: 'Планировщик', ok: null, note: unknown, service: 'scheduler' },
    ];
  }
  const [db, s3] = [health.db === 'ok', health.s3 === 'ok'];
  return [
    { title: 'Сервер', ok: true, note: 'Отвечает', service: 'api' },
    { title: 'База данных', ok: db, note: db ? 'Отвечает' : 'Не отвечает: войти и работать нельзя', service: 'db' },
    { title: 'Хранилище файлов', ok: s3, note: s3 ? 'Файлы доступны' : 'Файлы нельзя загрузить и скачать', service: 's3' },
    { title: 'Планировщик', ok: null, note: unknown, service: 'scheduler' },
  ];
}

/** Ответ `503` здесь обычный: в нём написано, что именно не работает. */
export async function loadHealth(): Promise<Health | null> {
  try {
    const body = await (await fetch('/api/health', { signal: AbortSignal.timeout(15_000) })).json();
    return typeof body?.db === 'string' && typeof body?.s3 === 'string' ? body : null;
  } catch {
    return null;
  }
}

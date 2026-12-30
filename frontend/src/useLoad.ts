import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from './api';
import type { AppError } from './errors/appError';

/** Загружает данные при открытии страницы. Путь `null` ничего не запрашивает. */
export function useLoad<T>(path: string | null) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    if (!path) return;
    let active = true;
    api<T>(path).then((result) => {
      if (!active) return;
      setData(result.ok ? result.body : null);
      setError(result.ok ? null : result.error);
    });
    return () => { active = false; };
  }, [path, version]);

  const reload = useCallback(() => {
    setError(null);
    setVersion((current) => current + 1);
  }, []);
  return { data, error, reload };
}

type Page<T> = { items: T[]; next: number | null };

/** Список, который догружается частями. Смена пути начинает его сначала. */
export function usePages<T>(path: string) {
  const [items, setItems] = useState<T[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  /** Ответ на прежний фильтр может прийти позже нового, такой отбрасывается. */
  const latest = useRef(0);

  const load = useCallback(async (before: number | null) => {
    const request = ++latest.current;
    setBusy(true);
    setError(null);
    const separator = path.includes('?') ? '&' : '?';
    const result = await api<Page<T>>(before === null ? path : `${path}${separator}before=${before}`);
    if (request !== latest.current) return;
    setBusy(false);
    if (result.ok) {
      setItems((current) => (before === null ? result.body.items : [...(current ?? []), ...result.body.items]));
      setNext(result.body.next);
    } else {
      setError(result.error);
      if (before === null) setItems(null);
    }
  }, [path]);

  useEffect(() => {
    load(null);
    return () => { latest.current += 1; };
  }, [load]);

  return {
    items, error, busy,
    hasMore: next !== null,
    reload: () => load(null),
    more: () => load(next),
    /** Повторяет то, что не удалось: первую загрузку или догрузку. */
    retry: () => load(items === null ? null : next),
  };
}

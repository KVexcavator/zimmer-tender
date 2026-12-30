import { useCallback, useEffect, useState } from 'react';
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

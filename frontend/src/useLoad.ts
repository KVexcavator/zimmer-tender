import { useCallback, useEffect, useState } from 'react';
import { api, errorMessage } from './api';

/** Загружает данные при открытии страницы. Путь `null` ничего не запрашивает. */
export function useLoad<T>(path: string | null) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    if (!path) return;
    let active = true;
    api<T>(path).then((result) => {
      if (!active) return;
      setData(result.ok ? result.body : null);
      setError(result.ok ? null : errorMessage(result));
    });
    return () => { active = false; };
  }, [path, version]);

  const reload = useCallback(() => setVersion((current) => current + 1), []);
  return { data, error, reload };
}

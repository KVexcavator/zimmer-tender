import { useState } from 'react';
import type { ApiResult } from '../api';
import { crashError, fieldText } from './appError';
import type { AppError } from './appError';

/** Запрос по действию пользователя: занятость и последняя ошибка. */
export function useRequest() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);

  /** `onDone` вызывается только при успехе, до его конца форма занята. */
  async function run<T>(request: Promise<ApiResult<T>>, onDone?: (body: T) => void | Promise<void>) {
    setBusy(true);
    try {
      const result = await request;
      setError(result.ok ? null : result.error);
      if (result.ok) await onDone?.(result.body);
    } catch (thrown) {
      console.error(thrown);
      setError(crashError(thrown));
    } finally {
      setBusy(false);
    }
  }

  return { busy, error, setError, run };
}

/** Значения формы вместе с запросом: ошибки сервера сами попадают к своим полям. */
export function useForm<V extends Record<string, string>>(initial: V) {
  const [values, setValues] = useState(initial);
  const request = useRequest();

  /** Свойства TextField. Ошибка поля показывается вместо подсказки. */
  function field(name: keyof V & string, hint?: string) {
    const problem = fieldText(request.error, name);
    return {
      value: values[name],
      onChange: (event: { target: { value: string } }) => {
        const { value } = event.target;
        setValues((current) => ({ ...current, [name]: value }));
      },
      error: problem !== undefined,
      helperText: problem ?? hint,
    };
  }

  return { ...request, values, setValues, field };
}

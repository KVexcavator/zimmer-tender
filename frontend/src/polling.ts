import { useEffect } from 'react';

type Tab = Pick<Document, 'hidden' | 'addEventListener' | 'removeEventListener'>;

/**
 * Повторяет проверку, пока вкладку видно. `check` возвращает, через сколько миллисекунд повторить.
 * Следующая проверка ждёт конца предыдущей, поэтому медленный сервер не получает очередь запросов.
 * Вернулись на вкладку: проверяем сразу. Результат вызова останавливает повторы.
 */
export function startPolling(check: () => Promise<number>, tab: Tab = document): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let running = false;
  let stopped = false;

  async function run() {
    clearTimeout(timer);
    if (running || stopped || tab.hidden) return;
    running = true;
    const delay = await check();
    running = false;
    if (!stopped) timer = setTimeout(run, delay);
  }

  tab.addEventListener('visibilitychange', run);
  run();
  return () => {
    stopped = true;
    clearTimeout(timer);
    tab.removeEventListener('visibilitychange', run);
  };
}

/** `check` должна быть постоянной (`useCallback`), иначе повторы начнутся заново. */
export function usePolling(check: () => Promise<number>) {
  useEffect(() => startPolling(check), [check]);
}

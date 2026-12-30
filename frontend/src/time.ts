/** Время Казахстана, UTC+5. Смещение задано явно: старые браузеры считают Алматы UTC+6. */
const FORMAT = new Intl.DateTimeFormat('ru-RU', { timeZone: 'Etc/GMT-5', dateStyle: 'short', timeStyle: 'medium' });

export function formatTime(iso: string): string {
  return FORMAT.format(new Date(iso));
}

/** Пока год набирают, поле отдаёт даты вроде 0020-03-01: такие ещё не отправляем. */
const isReady = (date: string) => date >= '2000' && date <= '2100-12-31';

export function setPeriod(query: URLSearchParams, { from, to }: { from: string; to: string }) {
  if (isReady(from)) query.set('from', from);
  if (isReady(to)) query.set('to', to);
}

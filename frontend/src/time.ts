/** Время Казахстана, UTC+5. Смещение задано явно: старые браузеры считают Алматы UTC+6. */
const FORMAT = new Intl.DateTimeFormat('ru-RU', { timeZone: 'Etc/GMT-5', dateStyle: 'short', timeStyle: 'medium' });

export function formatTime(iso: string): string {
  return FORMAT.format(new Date(iso));
}

import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { startPolling } from './polling';

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); });

function tab() {
  const listeners = new Set<() => void>();
  return {
    hidden: false,
    addEventListener: (_: string, listener: () => void) => { listeners.add(listener); },
    removeEventListener: (_: string, listener: () => void) => { listeners.delete(listener); },
    show(visible: boolean) { this.hidden = !visible; listeners.forEach((listener) => listener()); },
    listeners,
  };
}
const start = (check: () => Promise<number>, page: ReturnType<typeof tab>) => startPolling(check, page as unknown as Document);

it('проверяет сразу и повторяет через заданное время', async () => {
  const check = vi.fn(async () => 1000);
  const stop = start(check, tab());
  expect(check).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(3000);
  expect(check).toHaveBeenCalledTimes(4);
  stop();
  await vi.advanceTimersByTimeAsync(5000);
  expect(check).toHaveBeenCalledTimes(4);
});

it('в скрытой вкладке молчит, при возвращении проверяет сразу', async () => {
  const check = vi.fn(async () => 1000);
  const page = tab();
  const stop = start(check, page);
  await vi.advanceTimersByTimeAsync(0);
  page.show(false);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(check).toHaveBeenCalledTimes(1);
  page.show(true);
  expect(check).toHaveBeenCalledTimes(2);
  await vi.advanceTimersByTimeAsync(1000);
  expect(check).toHaveBeenCalledTimes(3);
  stop();
  expect(page.listeners.size).toBe(0);
});

it('не начинает новую проверку, пока не закончилась прежняя', async () => {
  const check = vi.fn(() => new Promise<number>((done) => { setTimeout(() => done(1000), 9000); }));
  const page = tab();
  const stop = start(check, page);
  page.show(true);
  await vi.advanceTimersByTimeAsync(8000);
  expect(check).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(2000);
  expect(check).toHaveBeenCalledTimes(2);
  stop();
});

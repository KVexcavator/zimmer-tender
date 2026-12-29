export function formatTiyn(value: number | string): string {
  const tiyn = Number(value);
  if (!Number.isSafeInteger(tiyn) || tiyn < 0) return '0,00 ₸';
  const whole = Math.floor(tiyn / 100);
  const cents = tiyn % 100;
  return `${whole.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ' ')},${cents.toString().padStart(2, '0')} ₸`;
}

export function parseTenge(input: string): number | null {
  const normalized = input.replace(/\s/g, '').replace(',', '.');
  if (!/^\d+(?:\.\d{0,2})?$/.test(normalized)) return null;
  const [whole, fraction = ''] = normalized.split('.');
  const wholeNumber = Number(whole);
  if (!Number.isSafeInteger(wholeNumber)) return null;
  const tiyn = wholeNumber * 100 + Number(fraction.padEnd(2, '0'));
  return Number.isSafeInteger(tiyn) ? tiyn : null;
}

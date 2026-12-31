import { Chip } from '@mui/material';
import { STATUSES } from './supplier';
import type { SupplierStatus } from './supplier';
import { TONES } from './theme';
import type { Tone } from './theme';

/** Единственный вид статуса на всех экранах. Смысл несёт слово, цвет только помогает. */
export function Status({ label, tone = 'neutral' }: { label: string; tone?: Tone }) {
  const { background, border, text } = TONES[tone];
  return <Chip size="small" label={label} sx={{ bgcolor: background, color: text, border: `1px solid ${border}`, fontWeight: 500 }} />;
}

export function SupplierStatusLabel({ status }: { status: SupplierStatus }) {
  return <Status {...STATUSES[status]} />;
}

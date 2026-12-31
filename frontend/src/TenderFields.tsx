import { InputAdornment, MenuItem, TextField } from '@mui/material';
import { VISIBILITY } from './tenderType';
import type { FieldSpec } from './tenderType';

type Props = { fields: FieldSpec[]; values: Record<string, string>; onChange: (key: string, value: string) => void };

/** Форма по описанию полей типа. Значения хранятся текстом. */
export function TenderFields({ fields, values, onChange }: Props) {
  return fields.map((field) => (
    <TextField
      key={field.key}
      label={field.title || 'Без названия'}
      required={field.required}
      value={values[field.key] ?? ''}
      onChange={(event) => onChange(field.key, event.target.value)}
      helperText={field.stage === null ? `Видят: ${VISIBILITY[field.visible_to].toLowerCase()}` : undefined}
      {...inputOf(field)}
    />
  ));
}

function inputOf({ kind, options }: FieldSpec) {
  switch (kind) {
    case 'string': return {};
    case 'text': return { multiline: true, minRows: 3 };
    case 'integer': return { slotProps: { htmlInput: { inputMode: 'numeric' as const } } };
    case 'amount': return { slotProps: { htmlInput: { inputMode: 'decimal' as const }, input: { endAdornment: <InputAdornment position="end">₸</InputAdornment> } } };
    case 'date': return { type: 'date', slotProps: { inputLabel: { shrink: true } } };
    // Не переключатель: обязательное поле требует ответа, а «нет» тоже ответ.
    case 'boolean': return choice([['true', 'Да'], ['false', 'Нет']]);
    case 'choice': return choice(options.filter(Boolean).map((option) => [option, option]));
  }
}

function choice(options: string[][]) {
  const empty = <MenuItem key="" value="">Не выбрано</MenuItem>;
  return { select: true, children: [empty, ...options.map(([value, title]) => <MenuItem key={value} value={value}>{title}</MenuItem>)] };
}

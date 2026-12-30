import { MenuItem, TextField } from '@mui/material';

type ChoiceProps = { label: string; all: string; options: Record<string, string>; value: string; onChange: (value: string) => void };

/** Выбор одного значения или всех сразу. */
export function Choice({ label, all, options, value, onChange }: ChoiceProps) {
  return (
    <TextField select size="small" label={label} value={value} onChange={(e) => onChange(e.target.value)} slotProps={{ select: { displayEmpty: true }, inputLabel: { shrink: true } }}>
      <MenuItem value="">{all}</MenuItem>
      {Object.entries(options).map(([code, title]) => <MenuItem key={code} value={code}>{title}</MenuItem>)}
    </TextField>
  );
}

type DateProps = { label: string; value: string; onChange: (value: string) => void };

export function DateField({ label, value, onChange }: DateProps) {
  return <TextField type="date" size="small" label={label} value={value} onChange={(e) => onChange(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />;
}

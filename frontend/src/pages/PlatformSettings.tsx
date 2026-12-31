import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Box, Button, Card, CardContent, Stack, TextField, Typography } from '@mui/material';
import { api } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useForm } from '../errors/useForm';
import { SETTINGS, SETTING_NAMES } from '../settings';
import type { PlatformSettings as Settings, SettingName } from '../settings';
import { wholeNumber } from '../tenderType';
import { useLoad } from '../useLoad';
import { useUnsaved } from '../useUnsaved';

export function PlatformSettings() {
  const { data, error, reload } = useLoad<Settings>('/api/admin/settings');
  return (
    <Stack spacing={2} sx={{ maxWidth: 640, mx: 'auto' }}>
      <Typography variant="h5" component="h1">Настройки площадки</Typography>
      <Alert severity="info">Значения можно задать уже сейчас. Действовать они начнут вместе с тендерами и предложениями, этих разделов на площадке пока нет.</Alert>
      <ErrorAlert error={error} onRetry={reload} />
      {!data && !error && <Typography>Загрузка…</Typography>}
      {data && <SettingsForm initial={data} />}
    </Stack>
  );
}

const textsOf = (settings: Settings) => Object.fromEntries(SETTING_NAMES.map((name) => [name, String(settings[name])])) as Record<SettingName, string>;

function SettingsForm({ initial }: { initial: Settings }) {
  const [current, setCurrent] = useState(initial);
  const [saved, setSaved] = useState(false);
  const { busy, error, run, values, setValues, field } = useForm(textsOf(initial));
  const dirty = SETTING_NAMES.some((name) => values[name].trim() !== String(current[name]));
  const { dialog } = useUnsaved(dirty);

  function submit(event: FormEvent) {
    event.preventDefault();
    setSaved(false);
    const numbers = Object.fromEntries(SETTING_NAMES.map((name) => [name, wholeNumber(values[name])]));
    const body = JSON.stringify({ ...numbers, version: current.version });
    return run(api<Settings>('/api/admin/settings', { method: 'PUT', body }), (result) => {
      setCurrent(result);
      setValues(textsOf(result));
      setSaved(true);
    });
  }

  return (
    <Card>
      <CardContent>
        <Stack component="form" noValidate spacing={3} onSubmit={submit}>
          {SETTING_NAMES.map((name) => (
            <Box key={name}>
              <TextField fullWidth label={SETTINGS[name].title} {...field(name)} slotProps={{ htmlInput: { inputMode: 'numeric' } }} />
              <Typography variant="body2" color="text.secondary" sx={{ mt: 0.5 }}>{SETTINGS[name].hint}</Typography>
            </Box>
          ))}
          <ErrorAlert error={error} />
          {saved && !dirty && <Alert severity="success">Настройки сохранены</Alert>}
          <Box><Button type="submit" variant="contained" disabled={busy || !dirty}>Сохранить</Button></Box>
        </Stack>
      </CardContent>
      {dialog}
    </Card>
  );
}

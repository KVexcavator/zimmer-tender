import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Button, Card, CardContent, Stack, TextField, Typography } from '@mui/material';
import { useNavigate } from 'react-router-dom';
import { api, errorMessage, fieldErrors, fieldProps } from '../api';
import type { FieldErrors } from '../api';
import { useSession } from '../session';

export function Password() {
  const { me, reload } = useSession();
  const navigate = useNavigate();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [repeat, setRepeat] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [changed, setChanged] = useState(false);
  const [busy, setBusy] = useState(false);
  const forced = me?.must_change_password ?? false;
  const mismatch = repeat !== '' && repeat !== next;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (mismatch) return;
    setError(null);
    setChanged(false);
    setBusy(true);
    const result = await api('/api/auth/password', {
      method: 'POST',
      body: JSON.stringify({ current_password: current, password: next }),
    });
    setErrors(fieldErrors(result));
    if (!result.ok) {
      setError(errorMessage(result));
    } else {
      setCurrent('');
      setNext('');
      setRepeat('');
      setChanged(true);
      await reload();
      if (forced) navigate('/', { replace: true });
    }
    setBusy(false);
  }

  return (
    <Card sx={{ maxWidth: 480, mx: 'auto' }}>
      <CardContent>
        <Stack component="form" spacing={2} onSubmit={submit}>
          <Typography variant="h5" component="h1">Смена пароля</Typography>
          {forced && <Alert severity="warning">Пароль временный. Задайте свой, чтобы продолжить работу.</Alert>}
          {error && <Alert severity="error">{error}</Alert>}
          {changed && <Alert severity="success">Пароль изменён, остальные сессии завершены</Alert>}
          <TextField required type="password" label={forced ? 'Временный пароль' : 'Текущий пароль'} value={current} onChange={(e) => setCurrent(e.target.value)} {...fieldProps(errors, 'current_password')} slotProps={{ htmlInput: { autoComplete: 'current-password' } }} />
          <TextField required type="password" label="Новый пароль" value={next} onChange={(e) => setNext(e.target.value)} {...fieldProps(errors, 'password', 'Не короче 8 символов')} slotProps={{ htmlInput: { autoComplete: 'new-password', minLength: 8 } }} />
          <TextField required type="password" label="Новый пароль ещё раз" error={mismatch} helperText={mismatch ? 'Пароли не совпадают' : undefined} value={repeat} onChange={(e) => setRepeat(e.target.value)} slotProps={{ htmlInput: { autoComplete: 'new-password' } }} />
          <Button type="submit" variant="contained" disabled={busy || mismatch}>Сменить пароль</Button>
        </Stack>
      </CardContent>
    </Card>
  );
}

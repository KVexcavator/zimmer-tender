import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Button, Card, CardContent, Stack, TextField, Typography } from '@mui/material';
import { useNavigate } from 'react-router-dom';
import { api } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { CLIENT_TEXTS } from '../errors/texts';
import { useForm } from '../errors/useForm';
import { useSession } from '../session';

const EMPTY = { current_password: '', password: '', repeat: '' };

export function Password() {
  const { me, reload } = useSession();
  const navigate = useNavigate();
  const { busy, error, setError, run, values, setValues, field } = useForm(EMPTY);
  const [changed, setChanged] = useState(false);
  const forced = me?.must_change_password ?? false;
  const mismatch = values.repeat !== '' && values.repeat !== values.password;

  function submit(event: FormEvent) {
    event.preventDefault();
    if (mismatch) return;
    setChanged(false);
    const { current_password, password } = values;
    return run(api('/api/auth/password', { method: 'POST', body: JSON.stringify({ current_password, password }) }), async () => {
      setValues(EMPTY);
      setChanged(true);
      const problem = await reload();
      setError(problem);
      if (forced && !problem) navigate('/', { replace: true });
    });
  }

  return (
    <Card sx={{ maxWidth: 480, mx: 'auto' }}>
      <CardContent>
        <Stack component="form" spacing={2} onSubmit={submit}>
          <Typography variant="h5" component="h1">Смена пароля</Typography>
          {forced && <Alert severity="warning">Пароль временный. Задайте свой, чтобы продолжить работу.</Alert>}
          <ErrorAlert error={error} />
          {changed && <Alert severity="success">Пароль изменён, остальные сессии завершены</Alert>}
          <TextField required type="password" label={forced ? 'Временный пароль' : 'Текущий пароль'} {...field('current_password')} slotProps={{ htmlInput: { autoComplete: 'current-password' } }} />
          <TextField required type="password" label="Новый пароль" {...field('password', 'Не короче 8 символов')} slotProps={{ htmlInput: { autoComplete: 'new-password', minLength: 8 } }} />
          <TextField required type="password" label="Новый пароль ещё раз" {...field('repeat')} error={mismatch} helperText={mismatch ? CLIENT_TEXTS.PASSWORDS_DIFFER : undefined} slotProps={{ htmlInput: { autoComplete: 'new-password' } }} />
          <Button type="submit" variant="contained" disabled={busy || mismatch}>Сменить пароль</Button>
        </Stack>
      </CardContent>
    </Card>
  );
}

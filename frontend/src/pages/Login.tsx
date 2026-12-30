import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Button, Card, CardContent, Stack, TextField } from '@mui/material';
import { Navigate, useLocation } from 'react-router-dom';
import { access } from '../access';
import { api, setAccessToken } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useForm } from '../errors/useForm';
import { useSession } from '../session';

export function Login() {
  const { me, reload } = useSession();
  const from = (useLocation().state as { from?: string } | null)?.from ?? '/';
  const [mode, setMode] = useState<'login' | 'register'>('login');
  const { busy, error, setError, run, values, field } = useForm({ email: '', password: '', full_name: '' });
  const [registered, setRegistered] = useState(false);

  // Прежняя страница могла принадлежать другой роли.
  if (me) return <Navigate to={access(me, from) === 'ok' ? from : '/'} replace />;

  function switchMode(next: 'login' | 'register') {
    setMode(next);
    setError(null);
    setRegistered(false);
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    const { email, password } = values;
    if (mode === 'register') {
      return run(api('/api/auth/register', { method: 'POST', body: JSON.stringify(values) }, false), () => {
        setMode('login');
        setRegistered(true);
      });
    }
    return run(api<{ access_token: string }>('/api/auth/login', { method: 'POST', body: JSON.stringify({ email, password }) }, false), async (body) => {
      setAccessToken(body.access_token);
      setError(await reload());
    });
  }

  return (
    <Card sx={{ maxWidth: 480, mx: 'auto' }}>
      <CardContent>
        <Stack component="form" noValidate={mode === 'register'} spacing={2} onSubmit={submit}>
          <Stack direction="row" spacing={1}>
            <Button variant={mode === 'login' ? 'contained' : 'outlined'} onClick={() => switchMode('login')}>Вход</Button>
            <Button variant={mode === 'register' ? 'contained' : 'outlined'} onClick={() => switchMode('register')}>Регистрация поставщика</Button>
          </Stack>
          <ErrorAlert error={error} />
          {registered && <Alert severity="success">Вы зарегистрированы, теперь войдите</Alert>}
          {mode === 'register' && (
            <TextField required label="ФИО" {...field('full_name')} slotProps={{ htmlInput: { autoComplete: 'name' } }} />
          )}
          <TextField required type="email" label="Email" {...field('email')} slotProps={{ htmlInput: { autoComplete: 'username' } }} />
          <TextField
            required
            type="password"
            label="Пароль"
            {...field('password', mode === 'register' ? 'Не короче 8 символов' : undefined)}
            slotProps={{ htmlInput: mode === 'register' ? { autoComplete: 'new-password' } : { autoComplete: 'current-password' } }}
          />
          <Button type="submit" variant="contained" disabled={busy}>{mode === 'login' ? 'Войти' : 'Зарегистрироваться'}</Button>
        </Stack>
      </CardContent>
    </Card>
  );
}

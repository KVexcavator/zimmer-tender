import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Button, Card, CardContent, Stack, TextField } from '@mui/material';
import { Navigate, useLocation } from 'react-router-dom';
import { access } from '../access';
import { api, errorMessage, fieldErrors, fieldProps, setAccessToken } from '../api';
import type { FieldErrors } from '../api';
import { useSession } from '../session';

export function Login() {
  const { me, reload } = useSession();
  const from = (useLocation().state as { from?: string } | null)?.from ?? '/';
  const [mode, setMode] = useState<'login' | 'register'>('login');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [fullName, setFullName] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [registered, setRegistered] = useState(false);
  const [busy, setBusy] = useState(false);

  // Прежняя страница могла принадлежать другой роли.
  if (me) return <Navigate to={access(me, from) === 'ok' ? from : '/'} replace />;

  function switchMode(next: 'login' | 'register') {
    setMode(next);
    setError(null);
    setErrors({});
    setRegistered(false);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    const result = mode === 'login'
      ? await api<{ access_token: string }>('/api/auth/login', { method: 'POST', body: JSON.stringify({ email, password }) }, false)
      : await api('/api/auth/register', { method: 'POST', body: JSON.stringify({ email, password, full_name: fullName }) }, false);
    setErrors(fieldErrors(result));
    if (!result.ok) {
      setError(errorMessage(result));
    } else if (mode === 'register') {
      setMode('login');
      setRegistered(true);
    } else {
      setAccessToken((result.body as { access_token: string }).access_token);
      await reload();
    }
    setBusy(false);
  }

  return (
    <Card sx={{ maxWidth: 480, mx: 'auto' }}>
      <CardContent>
        <Stack component="form" noValidate={mode === 'register'} spacing={2} onSubmit={submit}>
          <Stack direction="row" spacing={1}>
            <Button variant={mode === 'login' ? 'contained' : 'outlined'} onClick={() => switchMode('login')}>Вход</Button>
            <Button variant={mode === 'register' ? 'contained' : 'outlined'} onClick={() => switchMode('register')}>Регистрация поставщика</Button>
          </Stack>
          {error && <Alert severity="error">{error}</Alert>}
          {registered && <Alert severity="success">Вы зарегистрированы, теперь войдите</Alert>}
          {mode === 'register' && (
            <TextField required label="ФИО" value={fullName} onChange={(e) => setFullName(e.target.value)} {...fieldProps(errors, 'full_name')} slotProps={{ htmlInput: { autoComplete: 'name' } }} />
          )}
          <TextField required type="email" label="Email" value={email} onChange={(e) => setEmail(e.target.value)} {...fieldProps(errors, 'email')} slotProps={{ htmlInput: { autoComplete: 'username' } }} />
          <TextField
            required
            type="password"
            label="Пароль"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            {...fieldProps(errors, 'password', mode === 'register' ? 'Не короче 8 символов' : undefined)}
            slotProps={{ htmlInput: mode === 'register' ? { autoComplete: 'new-password' } : { autoComplete: 'current-password' } }}
          />
          <Button type="submit" variant="contained" disabled={busy}>{mode === 'login' ? 'Войти' : 'Зарегистрироваться'}</Button>
        </Stack>
      </CardContent>
    </Card>
  );
}

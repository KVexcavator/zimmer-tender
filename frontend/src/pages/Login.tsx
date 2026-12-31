import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Box, Button, Card, CardContent, Stack, Tab, Tabs, TextField, Typography } from '@mui/material';
import { Navigate, useLocation } from 'react-router-dom';
import { Brand } from '../Brand';
import { PasswordField } from '../PasswordField';
import { access } from '../access';
import { api, setAccessToken } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useForm } from '../errors/useForm';
import { useSession } from '../session';

type Mode = 'login' | 'register';

export function Login() {
  const { me, reload } = useSession();
  const from = (useLocation().state as { from?: string } | null)?.from ?? '/';
  const [mode, setMode] = useState<Mode>('login');
  const { busy, error, setError, run, values, field } = useForm({ email: '', password: '', full_name: '' });
  const [registered, setRegistered] = useState(false);

  // Прежняя страница могла принадлежать другой роли.
  if (me) return <Navigate to={access(me, from) === 'ok' ? from : '/'} replace />;

  function switchMode(next: Mode) {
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
    <Box sx={{ minHeight: 'calc(100vh - 64px)', display: 'grid', alignContent: 'center' }}>
      <Card sx={{ width: '100%', maxWidth: 440, mx: 'auto' }}>
        <CardContent sx={{ p: { xs: 2, sm: 4 } }}>
          <Stack spacing={1} sx={{ mb: 2, alignItems: 'center', textAlign: 'center' }}>
            <Brand />
            <Typography variant="body2" color="textSecondary" sx={{ textWrap: 'balance' }}>Закупки компании: тендеры, предложения и выбор победителя</Typography>
          </Stack>
          <Tabs value={mode} onChange={(_, next: Mode) => switchMode(next)} variant="fullWidth" aria-label="Вход или регистрация" sx={{ mb: 3 }}>
            <Tab value="login" label="Вход" />
            <Tab value="register" label="Регистрация поставщика" />
          </Tabs>
          <Stack component="form" noValidate={mode === 'register'} spacing={2} onSubmit={submit}>
            <ErrorAlert error={error} />
            {registered && <Alert severity="success">Вы зарегистрированы, теперь войдите</Alert>}
            {mode === 'register' && (
              <TextField required label="ФИО" {...field('full_name')} slotProps={{ htmlInput: { autoComplete: 'name' } }} />
            )}
            <TextField required type="email" label="Email" {...field('email')} slotProps={{ htmlInput: { autoComplete: 'username' } }} />
            {/* key: в другом режиме пароль снова скрыт. */}
            <PasswordField
              key={mode}
              label="Пароль"
              {...field('password', mode === 'register' ? 'Не короче 8 символов' : undefined)}
              autoComplete={mode === 'register' ? 'new-password' : 'current-password'}
            />
            <Button type="submit" variant="contained" size="large" disabled={busy}>{mode === 'login' ? 'Войти' : 'Зарегистрироваться'}</Button>
          </Stack>
        </CardContent>
      </Card>
    </Box>
  );
}

import { useEffect, useState } from 'react';
import { Alert, Button, Card, CardContent, Container, Stack, TextField, Typography } from '@mui/material';
import { api, refreshSession, setAccessToken } from './api';
import type { Me } from './api';

export default function App() {
  const [me, setMe] = useState<Me | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<'login' | 'register'>('login');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [fullName, setFullName] = useState('');
  const [companyName, setCompanyName] = useState('');
  const [bin, setBin] = useState('');
  const [supplierStatus, setSupplierStatus] = useState<string | null>(null);

  async function loadMe() {
    setLoading(true);
    await refreshSession();
    const result = await api<Me>('/api/auth/me');
    if (result.ok) setMe(result.body);
    else setMe(null);
    setLoading(false);
  }

  useEffect(() => { loadMe(); }, []);

  async function submit() {
    setError(null);
    const path = mode === 'login' ? '/api/auth/login' : '/api/auth/register';
    const body = mode === 'login'
      ? { email, password }
      : { email, password, full_name: fullName, company_name: companyName, bin };
    const result = await api<{ access_token?: string; role?: string; status?: string; message?: string }>(path, {
      method: 'POST',
      body: JSON.stringify(body),
    }, false);
    if (!result.ok) {
      setError((result.body as { message?: string } | null)?.message || 'Ошибка запроса');
      return;
    }
    if (mode === 'register') {
      setSupplierStatus(result.body?.status || 'pending');
      setMode('login');
    } else {
      setAccessToken(result.body?.access_token || null);
      await loadMe();
    }
  }

  async function logout() {
    await api('/api/auth/logout', { method: 'POST' }, false);
    setAccessToken(null);
    setMe(null);
  }

  async function loadSupplier() {
    const result = await api<{ status: string }>('/api/supplier/profile');
    if (result.ok && result.body) setSupplierStatus(result.body.status);
  }

  useEffect(() => { if (me?.role === 'supplier') loadSupplier(); }, [me]);

  return (
    <Container maxWidth="sm" sx={{ py: 6 }}>
      <Stack spacing={3}>
        <Typography variant="h4">Zimmer Tender</Typography>
        {loading ? <Typography>Загрузка…</Typography> : me ? (
          <Card>
            <CardContent>
              <Stack spacing={2}>
                <Typography variant="h6">Добро пожаловать, {me.full_name}</Typography>
                <Typography>Роль: {me.role}</Typography>
                {supplierStatus && <Typography>Статус поставщика: {supplierStatus}</Typography>}
                {me.must_change_password && <Alert severity="warning">Требуется сменить пароль</Alert>}
                <Button variant="outlined" onClick={logout}>Выйти</Button>
              </Stack>
            </CardContent>
          </Card>
        ) : (
          <Card>
            <CardContent>
              <Stack spacing={2}>
                <Stack direction="row" spacing={1}>
                  <Button variant={mode === 'login' ? 'contained' : 'outlined'} onClick={() => setMode('login')}>Вход</Button>
                  <Button variant={mode === 'register' ? 'contained' : 'outlined'} onClick={() => setMode('register')}>Регистрация поставщика</Button>
                </Stack>
                {error && <Alert severity="error">{error}</Alert>}
                {mode === 'register' && <>
                  <TextField label="ФИО" value={fullName} onChange={(e) => setFullName(e.target.value)} />
                  <TextField label="Название компании" value={companyName} onChange={(e) => setCompanyName(e.target.value)} />
                  <TextField label="БИН" value={bin} onChange={(e) => setBin(e.target.value)} />
                </>}
                <TextField label="Email" value={email} onChange={(e) => setEmail(e.target.value)} />
                <TextField label="Пароль" type="password" value={password} onChange={(e) => setPassword(e.target.value)} />
                <Button variant="contained" onClick={submit}>{mode === 'login' ? 'Войти' : 'Зарегистрироваться'}</Button>
                {supplierStatus && <Alert severity="success">Регистрация создана со статусом {supplierStatus}</Alert>}
              </Stack>
            </CardContent>
          </Card>
        )}
      </Stack>
    </Container>
  );
}

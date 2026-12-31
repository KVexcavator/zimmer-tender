import { useState } from 'react';
import type { FormEvent } from 'react';
import { Button, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle, MenuItem, Paper, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField, Typography } from '@mui/material';
import { ROLE_LABELS } from '../access';
import type { Role } from '../access';
import { PasswordField } from '../PasswordField';
import { Status } from '../Status';
import { api } from '../api';
import { clientError } from '../errors/appError';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useForm, useRequest } from '../errors/useForm';
import { useSession } from '../session';
import { useLoad } from '../useLoad';

type User = {
  id: number;
  email: string;
  full_name: string;
  role: Role;
  is_active: boolean;
  must_change_password: boolean;
};

/** Роль поставщика появляется только через регистрацию. */
const STAFF_ROLES: Role[] = ['manager', 'expert', 'approver', 'admin'];

type Action = { kind: 'create' } | { kind: 'edit' | 'toggle' | 'reset'; user: User };

export function Users() {
  const { me } = useSession();
  const { data: users, error, reload } = useLoad<User[]>('/api/admin/users');
  const [action, setAction] = useState<Action | null>(null);

  if (error) return <ErrorAlert error={error} onRetry={reload} />;
  if (!users) return <Typography>Загрузка…</Typography>;

  const close = () => setAction(null);
  const done = () => { close(); reload(); };

  return (
    <Stack spacing={2}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Typography variant="h5" component="h1">Пользователи</Typography>
        <Button variant="contained" onClick={() => setAction({ kind: 'create' })}>Добавить сотрудника</Button>
      </Stack>
      <TableContainer component={Paper}>
        <Table>
          <TableHead>
            <TableRow>
              <TableCell>Имя</TableCell>
              <TableCell>Роль</TableCell>
              <TableCell>Состояние</TableCell>
              <TableCell>Действия</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {users.map((user) => (
              <TableRow key={user.id}>
                <TableCell>{user.full_name}<br /><Typography variant="caption">{user.email}</Typography></TableCell>
                <TableCell>{ROLE_LABELS[user.role]}</TableCell>
                <TableCell>
                  {user.is_active
                    ? <Status label="Активен" tone="success" />
                    : <Status label="Отключён" />}
                  {user.is_active && user.must_change_password && <Typography variant="caption" sx={{ display: 'block' }}>Ждёт смены пароля</Typography>}
                </TableCell>
                <TableCell>
                  <Button size="small" onClick={() => setAction({ kind: 'edit', user })}>Изменить</Button>
                  {user.id !== me?.id && (
                    <>
                      <Button size="small" onClick={() => setAction({ kind: 'reset', user })}>Сбросить пароль</Button>
                      <Button size="small" color={user.is_active ? 'error' : 'success'} onClick={() => setAction({ kind: 'toggle', user })}>
                        {user.is_active ? 'Отключить' : 'Включить'}
                      </Button>
                    </>
                  )}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
      {action?.kind === 'create' && <UserDialog user={null} onClose={close} onDone={done} />}
      {action?.kind === 'edit' && <UserDialog user={action.user} onClose={close} onDone={done} />}
      {action?.kind === 'toggle' && <ToggleDialog user={action.user} onClose={close} onDone={done} />}
      {action?.kind === 'reset' && <ResetDialog user={action.user} onClose={close} onDone={done} />}
    </Stack>
  );
}

type DialogProps<U> = { user: U; onClose: () => void; onDone: () => void };

function UserDialog({ user, onClose, onDone }: DialogProps<User | null>) {
  const { me, reload: reloadMe } = useSession();
  const { busy, error, run, values: form, field } = useForm({
    full_name: user?.full_name ?? '',
    email: user?.email ?? '',
    role: user?.role ?? 'manager' as string,
    password: '',
  });
  const isSelf = user?.id === me?.id;
  const roleLocked = isSelf || user?.role === 'supplier';

  function submit(event: FormEvent) {
    event.preventDefault();
    const { full_name, email, role, password } = form;
    const request = user
      ? api(`/api/admin/users/${user.id}`, { method: 'PATCH', body: JSON.stringify(roleLocked ? { full_name, email } : { full_name, email, role }) })
      : api('/api/admin/users', { method: 'POST', body: JSON.stringify({ full_name, email, role, password }) });
    return run(request, async () => {
      if (isSelf) await reloadMe();
      onDone();
    });
  }

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <form noValidate onSubmit={submit}>
        <DialogTitle>{user ? 'Изменить пользователя' : 'Новый сотрудник'}</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            <ErrorAlert error={error} />
            <TextField required label="Имя" {...field('full_name')} />
            <TextField required label="Email" {...field('email')} />
            <TextField select label="Роль" disabled={roleLocked} {...field('role')}>
              {(user?.role === 'supplier' ? (['supplier'] as Role[]) : STAFF_ROLES).map((role) => (
                <MenuItem key={role} value={role}>{ROLE_LABELS[role]}</MenuItem>
              ))}
            </TextField>
            {!user && (
              <PasswordField label="Первый пароль" {...field('password', 'Не короче 8 символов. При первом входе сотрудник сменит его.')} autoComplete="new-password" />
            )}
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Отмена</Button>
          <Button type="submit" variant="contained" disabled={busy}>{user ? 'Сохранить' : 'Создать'}</Button>
        </DialogActions>
      </form>
    </Dialog>
  );
}

function ToggleDialog({ user, onClose, onDone }: DialogProps<User>) {
  const { busy, error, run } = useRequest();
  const confirm = () => run(api(`/api/admin/users/${user.id}`, { method: 'PATCH', body: JSON.stringify({ is_active: !user.is_active }) }), onDone);

  return (
    <Dialog open onClose={onClose}>
      <DialogTitle>{user.is_active ? 'Отключить' : 'Включить'}: {user.full_name}?</DialogTitle>
      <DialogContent>
        <Stack spacing={2}>
          <ErrorAlert error={error} />
          <DialogContentText>
            {user.is_active ? 'Пользователь сразу потеряет доступ, все его сессии завершатся.' : 'Пользователь снова сможет войти со своим паролем.'}
          </DialogContentText>
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Отмена</Button>
        <Button variant="contained" color={user.is_active ? 'error' : 'success'} disabled={busy} onClick={confirm}>Подтвердить</Button>
      </DialogActions>
    </Dialog>
  );
}

function ResetDialog({ user, onClose, onDone }: DialogProps<User>) {
  const [password, setPassword] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const { busy, error, setError, run } = useRequest();
  const confirm = () => run(
    api<{ temporary_password: string }>(`/api/admin/users/${user.id}/reset-password`, { method: 'POST' }),
    (body) => setPassword(body.temporary_password),
  );

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setError(null);
    } catch {
      setError(clientError('COPY_FAILED'));
    }
  }

  if (password) {
    // Закрывается только кнопкой: второй раз пароль не показать.
    return (
      <Dialog open>
        <DialogTitle>Временный пароль: {user.full_name}</DialogTitle>
        <DialogContent>
          <Stack spacing={2}>
            <ErrorAlert error={error} severity="warning" />
            <DialogContentText>Передайте его сотруднику. После закрытия окна пароль больше не показывается.</DialogContentText>
            <Typography sx={{ fontFamily: 'monospace', userSelect: 'all', wordBreak: 'break-all' }}>{password}</Typography>
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={() => copy(password)}>{copied ? 'Скопировано' : 'Скопировать'}</Button>
          <Button variant="contained" onClick={onDone}>Готово</Button>
        </DialogActions>
      </Dialog>
    );
  }

  return (
    <Dialog open onClose={onClose}>
      <DialogTitle>Сбросить пароль: {user.full_name}?</DialogTitle>
      <DialogContent>
        <Stack spacing={2}>
          <ErrorAlert error={error} />
          <DialogContentText>Старый пароль перестанет работать, все сессии завершатся. Вы получите временный пароль.</DialogContentText>
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Отмена</Button>
        <Button variant="contained" color="error" disabled={busy} onClick={confirm}>Сбросить</Button>
      </DialogActions>
    </Dialog>
  );
}

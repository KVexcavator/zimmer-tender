import { useEffect, useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Button, Card, CardContent, Stack, TextField, Typography } from '@mui/material';
import { StatusChip } from '../StatusChip';
import { api, errorMessage, fieldErrors, fieldProps } from '../api';
import type { FieldErrors } from '../api';
import type { Supplier } from '../supplier';
import { useLoad } from '../useLoad';

const EMPTY = { name: '', bin: '', address: '', phone: '', contact_person: '' };

export function Profile() {
  const { data: supplier, error: loadError, reload } = useLoad<Supplier>('/api/supplier/profile');
  const [form, setForm] = useState(EMPTY);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!supplier) return;
    const { name, bin, address, phone, contact_person } = supplier;
    setForm({ name: name ?? '', bin: bin ?? '', address, phone, contact_person });
  }, [supplier]);

  if (loadError) return <Alert severity="error">{loadError}</Alert>;
  if (!supplier) return <Typography>Загрузка…</Typography>;

  const blocked = supplier.status === 'blocked';
  const companyChanged = form.name.trim() !== supplier.name || form.bin !== supplier.bin;

  function field(name: keyof typeof EMPTY, label: string, hint?: string) {
    return {
      label,
      value: form[name],
      disabled: blocked,
      onChange: (event: { target: { value: string } }) => {
        setSaved(false);
        setForm({ ...form, [name]: event.target.value });
      },
      ...fieldProps(errors, name, hint),
    };
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setSaved(false);
    const result = await api('/api/supplier/profile', { method: 'PUT', body: JSON.stringify(form) });
    setErrors(fieldErrors(result));
    setError(result.ok ? null : errorMessage(result));
    if (result.ok) {
      setSaved(true);
      reload();
    }
    setBusy(false);
  }

  return (
    <Card sx={{ maxWidth: 600, mx: 'auto' }}>
      <CardContent>
        <Stack component="form" noValidate spacing={2} onSubmit={submit}>
          <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
            <Typography variant="h5" component="h1">Мой профиль</Typography>
            <StatusChip status={supplier.status} />
          </Stack>
          {supplier.status === 'incomplete' && <Alert severity="info">Заполните компанию и БИН, чтобы пройти аккредитацию.</Alert>}
          {supplier.status === 'pending' && <Alert severity="info">Менеджер проверяет профиль.</Alert>}
          {supplier.status === 'rejected' && (
            <Alert severity="warning">Причина отказа: {supplier.decision_reason}. Исправьте профиль, и он снова уйдёт на проверку.</Alert>
          )}
          {blocked && <Alert severity="error">Профиль заблокирован, изменить его нельзя. Причина: {supplier.decision_reason}</Alert>}
          {supplier.status === 'accredited' && companyChanged && (
            <Alert severity="warning">После смены названия или БИН аккредитация сбросится, профиль уйдёт на новую проверку.</Alert>
          )}
          {error && <Alert severity="error">{error}</Alert>}
          {saved && <Alert severity="success">Профиль сохранён</Alert>}
          <TextField required {...field('name', 'Название компании')} />
          <TextField required {...field('bin', 'БИН', '12 цифр')} slotProps={{ htmlInput: { inputMode: 'numeric', maxLength: 12 } }} />
          <TextField {...field('address', 'Адрес')} />
          <TextField {...field('phone', 'Телефон')} />
          <TextField {...field('contact_person', 'Контактное лицо')} />
          {!blocked && <Button type="submit" variant="contained" disabled={busy}>Сохранить</Button>}
        </Stack>
      </CardContent>
    </Card>
  );
}

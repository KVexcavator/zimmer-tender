import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, Button, Card, CardContent, Dialog, DialogActions, DialogContent, DialogTitle, Stack, TextField, Typography } from '@mui/material';
import { Link, useParams } from 'react-router-dom';
import { StatusChip } from '../StatusChip';
import { api, errorMessage, fieldErrors, fieldProps } from '../api';
import type { FieldErrors } from '../api';
import { useSession } from '../session';
import { DECISIONS } from '../supplier';
import type { Decision, Supplier } from '../supplier';
import { useLoad } from '../useLoad';

export function SupplierCard() {
  const { id } = useParams();
  const { me } = useSession();
  const { data: supplier, error, reload } = useLoad<Supplier>(`/api/suppliers/${id}`);
  const [decision, setDecision] = useState<Decision | null>(null);

  if (error) return <Alert severity="error">{error}</Alert>;
  if (!supplier) return <Typography>Загрузка…</Typography>;

  const rows = [
    ['БИН', supplier.bin],
    ['Адрес', supplier.address],
    ['Телефон', supplier.phone],
    ['Контактное лицо', supplier.contact_person],
    ['Зарегистрировал', `${supplier.user_name}, ${supplier.user_email}`],
    ['Причина решения', supplier.decision_reason],
  ];

  return (
    <Stack spacing={2} sx={{ alignItems: 'flex-start' }}>
      <Button component={Link} to="/suppliers">← Все поставщики</Button>
      <Card sx={{ width: '100%' }}>
        <CardContent>
          <Stack spacing={2}>
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
              <Typography variant="h5" component="h1">{supplier.name ?? 'Компания не указана'}</Typography>
              <StatusChip status={supplier.status} />
            </Stack>
            {rows.map(([label, value]) => (
              <Typography key={label}><b>{label}:</b> {value || '—'}</Typography>
            ))}
            {me?.role === 'manager' && (
              <Stack direction="row" spacing={2}>
                {DECISIONS[supplier.status].map((item) => (
                  <Button key={item.status} variant="contained" color={item.color} onClick={() => setDecision(item)}>{item.label}</Button>
                ))}
              </Stack>
            )}
          </Stack>
        </CardContent>
      </Card>
      {decision && (
        <DecisionDialog
          supplier={supplier}
          decision={decision}
          onClose={() => setDecision(null)}
          onDone={() => { setDecision(null); reload(); }}
        />
      )}
    </Stack>
  );
}

function DecisionDialog({ supplier, decision, onClose, onDone }: { supplier: Supplier; decision: Decision; onClose: () => void; onDone: () => void }) {
  const [reason, setReason] = useState('');
  const [errors, setErrors] = useState<FieldErrors>({});
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    const result = await api(`/api/suppliers/${supplier.id}/decision`, {
      method: 'POST',
      body: JSON.stringify({ status: decision.status, reason }),
    });
    setBusy(false);
    if (result.ok) return onDone();
    const fields = fieldErrors(result);
    setErrors(fields);
    setError(fields.reason ? null : errorMessage(result));
  }

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <form noValidate onSubmit={submit}>
        <DialogTitle>{decision.label}: {supplier.name}</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            {error && <Alert severity="error">{error}</Alert>}
            <TextField autoFocus required multiline minRows={2} label="Причина" value={reason} onChange={(e) => setReason(e.target.value)} {...fieldProps(errors, 'reason', 'Её увидит поставщик')} />
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Отмена</Button>
          <Button type="submit" variant="contained" color={decision.color} disabled={busy}>Подтвердить</Button>
        </DialogActions>
      </form>
    </Dialog>
  );
}

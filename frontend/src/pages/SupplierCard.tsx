import { useState } from 'react';
import type { FormEvent } from 'react';
import { Box, Button, Card, CardContent, Dialog, DialogActions, DialogContent, DialogTitle, Stack, TextField, Typography } from '@mui/material';
import { useParams } from 'react-router-dom';
import { Loading, Page } from '../Page';
import { SupplierStatusLabel } from '../Status';
import { api } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useForm } from '../errors/useForm';
import { useSession } from '../session';
import { DECISIONS } from '../supplier';
import type { Decision, Supplier } from '../supplier';
import { useLoad } from '../useLoad';

const BACK = { to: '/suppliers', title: 'Все поставщики' };

export function SupplierCard() {
  const { id } = useParams();
  const { me } = useSession();
  const { data: supplier, error, reload } = useLoad<Supplier>(`/api/suppliers/${id}`);
  const [decision, setDecision] = useState<Decision | null>(null);

  if (!supplier) return <Page title="Поставщик" back={BACK}>{error ? <ErrorAlert error={error} onRetry={reload} /> : <Loading />}</Page>;

  const rows = [
    ['БИН', supplier.bin],
    ['Адрес', supplier.address],
    ['Телефон', supplier.phone],
    ['Контактное лицо', supplier.contact_person],
    ['Зарегистрировал', `${supplier.user_name}, ${supplier.user_email}`],
    ['Причина решения', supplier.decision_reason],
  ];

  const decisions = me?.role === 'manager' ? DECISIONS[supplier.status] : [];
  return (
    <Page title={supplier.name ?? 'Компания не указана'} back={BACK} status={<SupplierStatusLabel status={supplier.status} />}>
      <ErrorAlert error={error} onRetry={reload} />
      <Card>
        <CardContent>
          <Stack spacing={3}>
            <Box component="dl" sx={{ m: 0, display: 'grid', gap: 2.5, gridTemplateColumns: { xs: '1fr', sm: '1fr 1fr' } }}>
              {rows.map(([label, value]) => (
                <Box key={label} sx={{ minWidth: 0 }}>
                  <Typography component="dt" variant="body2" color="textSecondary">{label}</Typography>
                  <Typography component="dd" sx={{ m: 0, overflowWrap: 'anywhere' }}>{value || '—'}</Typography>
                </Box>
              ))}
            </Box>
            {decisions.length > 0 && (
              <Stack direction="row" sx={{ flexWrap: 'wrap', gap: 2 }}>
                {decisions.map((item) => (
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
    </Page>
  );
}

function DecisionDialog({ supplier, decision, onClose, onDone }: { supplier: Supplier; decision: Decision; onClose: () => void; onDone: () => void }) {
  const { busy, error, run, values, field } = useForm({ reason: '' });

  function submit(event: FormEvent) {
    event.preventDefault();
    return run(api(`/api/suppliers/${supplier.id}/decision`, {
      method: 'POST',
      body: JSON.stringify({ status: decision.status, reason: values.reason }),
    }), onDone);
  }

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <form noValidate onSubmit={submit}>
        <DialogTitle>{decision.label}: {supplier.name}</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            <ErrorAlert error={error} />
            <TextField autoFocus required multiline minRows={2} label="Причина" {...field('reason', 'Её увидит поставщик')} />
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

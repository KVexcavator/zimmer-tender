import { useEffect, useState } from 'react';
import { Card, CardContent, Stack, Typography } from '@mui/material';
import { ROLE_LABELS } from '../access';
import { api } from '../api';
import { useSession } from '../session';

const STATUS_LABELS: Record<string, string> = {
  incomplete: 'профиль не заполнен',
  pending: 'на проверке',
  accredited: 'аккредитован',
  rejected: 'отклонён',
  blocked: 'заблокирован',
};

export function Home() {
  const { me } = useSession();
  const [status, setStatus] = useState<string | null>(null);
  const role = me?.role;

  useEffect(() => {
    if (role !== 'supplier') return;
    api<{ status: string }>('/api/supplier/profile').then((result) => {
      if (result.ok && result.body) setStatus(result.body.status);
    });
  }, [role]);

  if (!me) return null;
  return (
    <Card>
      <CardContent>
        <Stack spacing={1}>
          <Typography variant="h5" component="h1">Добро пожаловать, {me.full_name}</Typography>
          <Typography>Роль: {ROLE_LABELS[me.role]}</Typography>
          {status && <Typography>Статус поставщика: {STATUS_LABELS[status] ?? status}</Typography>}
        </Stack>
      </CardContent>
    </Card>
  );
}

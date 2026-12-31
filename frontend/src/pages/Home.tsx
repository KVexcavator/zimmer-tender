import { Alert, Button, Card, CardContent, Stack, Typography } from '@mui/material';
import { Link } from 'react-router-dom';
import { SupplierStatusLabel } from '../Status';
import { ROLE_LABELS } from '../access';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useSession } from '../session';
import type { Supplier } from '../supplier';
import { useLoad } from '../useLoad';

export function Home() {
  const { me } = useSession();
  const { data: supplier, error, reload } = useLoad<Supplier>(me?.role === 'supplier' ? '/api/supplier/profile' : null);

  if (!me) return null;
  return (
    <Card>
      <CardContent>
        <Stack spacing={2} sx={{ alignItems: 'flex-start' }}>
          <Typography variant="h5" component="h1">Добро пожаловать, {me.full_name}</Typography>
          <Typography>Роль: {ROLE_LABELS[me.role]}</Typography>
          <ErrorAlert error={error} onRetry={reload} />
          {supplier && <SupplierStatusLabel status={supplier.status} />}
          {supplier?.status === 'incomplete' && (
            <Alert severity="info" action={<Button component={Link} to="/profile" color="inherit" size="small">Заполнить</Button>}>
              Заполните компанию и БИН, чтобы пройти аккредитацию.
            </Alert>
          )}
        </Stack>
      </CardContent>
    </Card>
  );
}

import { useState } from 'react';
import { Link, MenuItem, Paper, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField, Typography } from '@mui/material';
import { Link as RouterLink } from 'react-router-dom';
import { SupplierStatusLabel } from '../Status';
import { ErrorAlert } from '../errors/ErrorAlert';
import { STATUSES } from '../supplier';
import type { Supplier, SupplierStatus } from '../supplier';
import { useLoad } from '../useLoad';

export function Suppliers() {
  const { data: suppliers, error, reload } = useLoad<Supplier[]>('/api/suppliers');
  const [filter, setFilter] = useState<SupplierStatus | 'all'>('all');

  if (error) return <ErrorAlert error={error} onRetry={reload} />;
  if (!suppliers) return <Typography>Загрузка…</Typography>;
  const shown = suppliers.filter((supplier) => filter === 'all' || supplier.status === filter);

  return (
    <Stack spacing={2}>
      <Typography variant="h5" component="h1">Поставщики</Typography>
      <TextField select label="Статус" size="small" value={filter} onChange={(e) => setFilter(e.target.value as SupplierStatus | 'all')} sx={{ maxWidth: 260 }}>
        <MenuItem value="all">Все ({suppliers.length})</MenuItem>
        {(Object.keys(STATUSES) as SupplierStatus[]).map((status) => (
          <MenuItem key={status} value={status}>
            {STATUSES[status].label} ({suppliers.filter((supplier) => supplier.status === status).length})
          </MenuItem>
        ))}
      </TextField>
      <TableContainer component={Paper}>
        <Table>
          <TableHead>
            <TableRow>
              <TableCell>Компания</TableCell>
              <TableCell>БИН</TableCell>
              <TableCell>Зарегистрировал</TableCell>
              <TableCell>Статус</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {shown.map((supplier) => (
              <TableRow key={supplier.id}>
                <TableCell>
                  <Link component={RouterLink} to={`/suppliers/${supplier.id}`}>{supplier.name ?? 'Не указана'}</Link>
                </TableCell>
                <TableCell>{supplier.bin ?? '—'}</TableCell>
                <TableCell>{supplier.user_name}<br />{supplier.user_email}</TableCell>
                <TableCell><SupplierStatusLabel status={supplier.status} /></TableCell>
              </TableRow>
            ))}
            {shown.length === 0 && <TableRow><TableCell colSpan={4}>Поставщиков нет</TableCell></TableRow>}
          </TableBody>
        </Table>
      </TableContainer>
    </Stack>
  );
}

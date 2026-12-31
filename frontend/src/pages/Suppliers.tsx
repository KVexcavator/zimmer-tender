import { useState } from 'react';
import { Card, CardContent, Link, MenuItem, Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField } from '@mui/material';
import { Link as RouterLink } from 'react-router-dom';
import { Empty, Loading, Note, Page, TextCell } from '../Page';
import { SupplierStatusLabel } from '../Status';
import { HINTS } from '../access';
import { ErrorAlert } from '../errors/ErrorAlert';
import { STATUSES } from '../supplier';
import type { Supplier, SupplierStatus } from '../supplier';
import { useLoad } from '../useLoad';

export function Suppliers() {
  const { data: suppliers, error, reload } = useLoad<Supplier[]>('/api/suppliers');
  const [filter, setFilter] = useState<SupplierStatus | 'all'>('all');

  const shown = suppliers?.filter((supplier) => filter === 'all' || supplier.status === filter);

  return (
    <Page title="Поставщики" hint={HINTS['/suppliers']}>
      <ErrorAlert error={error} onRetry={reload} />
      {!suppliers && !error && <Loading />}
      {suppliers && suppliers.length > 0 && (
        <Card>
          <CardContent>
            <TextField select label="Статус" size="small" value={filter} onChange={(e) => setFilter(e.target.value as SupplierStatus | 'all')} sx={{ width: '100%', maxWidth: 300 }}>
              <MenuItem value="all">Все ({suppliers.length})</MenuItem>
              {(Object.keys(STATUSES) as SupplierStatus[]).map((status) => (
                <MenuItem key={status} value={status}>
                  {STATUSES[status].label} ({suppliers.filter((supplier) => supplier.status === status).length})
                </MenuItem>
              ))}
            </TextField>
          </CardContent>
        </Card>
      )}
      {suppliers?.length === 0 && <Empty title="Поставщиков пока нет" text="Компания появится здесь, когда зарегистрируется на странице входа." />}
      {suppliers && suppliers.length > 0 && shown?.length === 0 && <Empty title="Поставщиков нет" text="С таким статусом нет ни одной компании." />}
      {shown && shown.length > 0 && (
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
                  <TextCell>
                    <Link component={RouterLink} to={`/suppliers/${supplier.id}`}>{supplier.name ?? 'Не указана'}</Link>
                  </TextCell>
                  <TableCell>{supplier.bin ?? '—'}</TableCell>
                  <TextCell>{supplier.user_name}<Note>{supplier.user_email}</Note></TextCell>
                  <TableCell><SupplierStatusLabel status={supplier.status} /></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </TableContainer>
      )}
    </Page>
  );
}

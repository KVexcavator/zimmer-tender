import { Alert, Button, Link, Paper, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, Typography } from '@mui/material';
import { Link as RouterLink, useLocation } from 'react-router-dom';
import { Status } from '../Status';
import { ErrorAlert } from '../errors/ErrorAlert';
import { STAGES } from '../tenderType';
import type { TenderType } from '../tenderType';
import { useLoad } from '../useLoad';

export function TenderTypes() {
  const { data: types, error, reload } = useLoad<TenderType[]>('/api/admin/tender-types');
  const saved = (useLocation().state as { saved?: string } | null)?.saved;

  return (
    <Stack spacing={2}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Typography variant="h5" component="h1">Типы тендеров</Typography>
        <Button variant="contained" component={RouterLink} to="/tender-types/new">Создать тип</Button>
      </Stack>
      {saved && <Alert severity="success">{saved}</Alert>}
      <ErrorAlert error={error} onRetry={reload} />
      {!types && !error && <Typography>Загрузка…</Typography>}
      {types && (
        <TableContainer component={Paper}>
          <Table>
            <TableHead>
              <TableRow>
                <TableCell>Название</TableCell>
                <TableCell>Этапы</TableCell>
                <TableCell>Полей</TableCell>
                <TableCell>Версия</TableCell>
                <TableCell>Состояние</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {types.map(({ id, title, is_active, version, settings }) => (
                <TableRow key={id} sx={{ verticalAlign: 'top' }}>
                  <TableCell sx={{ overflowWrap: 'anywhere' }}>
                    <Link component={RouterLink} to={`/tender-types/${id}`}>{title}</Link>
                    <Typography variant="body2" color="textSecondary">{settings.description}</Typography>
                  </TableCell>
                  <TableCell>{settings.stages.map((stage) => <div key={stage.kind}>{STAGES[stage.kind]}</div>)}</TableCell>
                  <TableCell>{settings.fields.length}</TableCell>
                  <TableCell>{version}</TableCell>
                  <TableCell>{is_active ? <Status label="Активен" tone="success" /> : <Status label="Отключён" />}</TableCell>
                </TableRow>
              ))}
              {types.length === 0 && <TableRow><TableCell colSpan={5}>Типов пока нет</TableCell></TableRow>}
            </TableBody>
          </Table>
        </TableContainer>
      )}
    </Stack>
  );
}

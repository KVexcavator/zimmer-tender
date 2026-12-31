import { Alert, Button, Link, Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow } from '@mui/material';
import { Link as RouterLink, useLocation } from 'react-router-dom';
import { Empty, Loading, Note, Page, TextCell } from '../Page';
import { HINTS } from '../access';
import { Status } from '../Status';
import { ErrorAlert } from '../errors/ErrorAlert';
import { STAGES } from '../tenderType';
import type { TenderType } from '../tenderType';
import { useLoad } from '../useLoad';

export function TenderTypes() {
  const { data: types, error, reload } = useLoad<TenderType[]>('/api/admin/tender-types');
  const saved = (useLocation().state as { saved?: string } | null)?.saved;

  return (
    <Page title="Типы тендеров" hint={HINTS['/tender-types']} action={<Button variant="contained" component={RouterLink} to="/tender-types/new">Создать тип</Button>}>
      {saved && <Alert severity="success">{saved}</Alert>}
      <ErrorAlert error={error} onRetry={reload} />
      {!types && !error && <Loading />}
      {types?.length === 0 && <Empty title="Типов пока нет" text="Создайте первый: по нему менеджер будет собирать тендер." />}
      {types && types.length > 0 && (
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
                  <TextCell>
                    <Link component={RouterLink} to={`/tender-types/${id}`}>{title}</Link>
                    <Note>{settings.description}</Note>
                  </TextCell>
                  <TableCell>{settings.stages.map((stage) => <div key={stage.kind}>{STAGES[stage.kind]}</div>)}</TableCell>
                  <TableCell>{settings.fields.length}</TableCell>
                  <TableCell>{version}</TableCell>
                  <TableCell>{is_active ? <Status label="Активен" tone="success" /> : <Status label="Отключён" />}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </TableContainer>
      )}
    </Page>
  );
}

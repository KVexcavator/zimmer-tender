import { useState } from 'react';
import { Alert, Box, Button, Paper, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField, Typography } from '@mui/material';
import { useSearchParams } from 'react-router-dom';
import { CopyButton } from '../errors/CopyButton';
import { ErrorAlert } from '../errors/ErrorAlert';
import { FAILURE_CODES, NO_FILTER, SOURCES, failureReport, failuresPath, requestNumber } from '../failures';
import type { Failure, FailureFilter } from '../failures';
import { Choice, DateField } from '../filters';
import { formatTime } from '../time';
import { usePages } from '../useLoad';

export function Failures() {
  const [params, setParams] = useSearchParams();
  const [filter, setFilter] = useState<FailureFilter>({ ...NO_FILTER, request: params.get('request') ?? '' });
  const { items, error, busy, hasMore, reload, more, retry } = usePages<Failure>(failuresPath(filter));
  const number = requestNumber(filter.request);

  /** Номер остаётся в адресе: страницу можно обновить или отправить ссылкой. */
  function change(next: FailureFilter) {
    setFilter(next);
    const request = requestNumber(next.request);
    setParams(request ? { request } : {}, { replace: true });
  }

  return (
    <Stack spacing={2}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Typography variant="h5" component="h1">Журнал сбоев</Typography>
        <Button disabled={busy} onClick={reload}>Обновить</Button>
      </Stack>
      <Filters filter={filter} onChange={change} />
      {items && items.length > 0 && (
        <TableContainer component={Paper}>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>Время (UTC+5)</TableCell>
                <TableCell>Номер</TableCell>
                <TableCell>Что сломалось</TableCell>
                <TableCell>У кого</TableCell>
                <TableCell>Версия</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {items.map((failure) => <FailureRow key={`${failure.id} ${number}`} failure={failure} startOpen={number !== null} />)}
            </TableBody>
          </Table>
        </TableContainer>
      )}
      {items?.length === 0 && <Empty filter={filter} />}
      {!items && !error && <Typography>Загрузка…</Typography>}
      <ErrorAlert error={error} onRetry={retry} />
      {items && hasMore && !error && <Button variant="outlined" disabled={busy} onClick={more}>Показать ещё</Button>}
    </Stack>
  );
}

function Empty({ filter }: { filter: FailureFilter }) {
  const path = failuresPath(filter);
  const number = requestNumber(filter.request);
  if (path === failuresPath(NO_FILTER)) return <Alert severity="success">Сбоев нет</Alert>;
  if (!number) return <Alert severity="info">С такими фильтрами сбоев нет.</Alert>;
  if (path !== failuresPath({ ...NO_FILTER, request: number })) return <Alert severity="info">Сбоя {number} с такими фильтрами нет. Уберите остальные фильтры.</Alert>;
  return (
    <Alert severity="info">
      Сбоя {number} в журнале нет. Возможные причины:
      <ul>
        <li>запись ещё не сохранилась: если база была недоступна, она появится в течение минуты после её возвращения, нажмите «Обновить»;</li>
        <li>сервер перезапустили раньше, чем он сохранил запись;</li>
        <li>запись старая и удалена по сроку хранения.</li>
      </ul>
      Тот же номер есть в выводе сервера: <code>docker compose logs api scheduler | grep {number}</code>
    </Alert>
  );
}

function FailureRow({ failure, startOpen }: { failure: Failure; startOpen: boolean }) {
  const [open, setOpen] = useState(startOpen);
  return (
    <TableRow sx={{ verticalAlign: 'top' }}>
      <TableCell sx={{ whiteSpace: 'nowrap' }}>{formatTime(failure.occurred_at)}</TableCell>
      <TableCell sx={{ fontFamily: 'monospace' }}>{failure.request_id}</TableCell>
      <TableCell sx={{ overflowWrap: 'anywhere' }}>
        {FAILURE_CODES[failure.code] ?? failure.code}
        <Typography variant="caption" sx={{ display: 'block' }}>
          {SOURCES[failure.source] ?? failure.source}{failure.path && `: ${failure.method} ${failure.path}`}
        </Typography>
        <Button size="small" sx={{ display: 'block', p: 0, minWidth: 0 }} aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? 'Скрыть' : 'Причина'}
        </Button>
        {open && (
          <Stack spacing={1} sx={{ my: 1, alignItems: 'flex-start' }}>
            <Box sx={{ fontFamily: 'monospace', fontSize: 13, whiteSpace: 'pre-wrap' }}>{failure.cause}</Box>
            <CopyButton text={failureReport(failure)} />
          </Stack>
        )}
      </TableCell>
      <TableCell>
        {failure.user_name ?? (failure.user_id === null ? '—' : `№${failure.user_id}`)}
        {failure.user_email && <Typography variant="caption" sx={{ display: 'block' }}>{failure.user_email}</Typography>}
      </TableCell>
      <TableCell>{failure.app_version}</TableCell>
    </TableRow>
  );
}

function Filters({ filter, onChange }: { filter: FailureFilter; onChange: (filter: FailureFilter) => void }) {
  const set = (change: Partial<FailureFilter>) => onChange({ ...filter, ...change });
  const unfinished = filter.request.trim() !== '' && requestNumber(filter.request) === null;
  return (
    <Stack spacing={1}>
      <Box sx={{ display: 'grid', gap: 2, gridTemplateColumns: { xs: '1fr', sm: '1fr 1fr', md: 'repeat(3, 1fr)' } }}>
        <TextField
          size="small"
          label="Номер обращения"
          value={filter.request}
          onChange={(e) => set({ request: e.target.value })}
          helperText={unfinished && 'Нужны все 8 знаков, например 7f3a9c21'}
        />
        <Choice label="Источник" all="Все источники" options={SOURCES} value={filter.source} onChange={(source) => set({ source })} />
        <Choice label="Вид сбоя" all="Все виды" options={FAILURE_CODES} value={filter.code} onChange={(code) => set({ code })} />
        <DateField label="С даты" value={filter.from} onChange={(from) => set({ from })} />
        <DateField label="По дату" value={filter.to} onChange={(to) => set({ to })} />
      </Box>
      <Button sx={{ alignSelf: 'flex-end' }} onClick={() => onChange(NO_FILTER)}>Сбросить фильтры</Button>
    </Stack>
  );
}

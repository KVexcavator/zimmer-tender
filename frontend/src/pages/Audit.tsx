import { useMemo, useState } from 'react';
import { Autocomplete, Box, Button, FormControlLabel, MenuItem, Paper, Stack, Switch, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField, Typography } from '@mui/material';
import { ACTIONS, NO_FILTER, NUMBERED, OBJECTS, auditPath, detailLines, objectText } from '../audit';
import type { AuditEvent, AuditFilter } from '../audit';
import { ErrorAlert } from '../errors/ErrorAlert';
import { formatTime } from '../time';
import { useLoad, usePages } from '../useLoad';

export function Audit() {
  const [filter, setFilter] = useState(NO_FILTER);
  const { items, error, busy, hasMore, reload, more, retry } = usePages<AuditEvent>(auditPath(filter));

  return (
    <Stack spacing={2}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Typography variant="h5" component="h1">Журнал действий</Typography>
        <Button disabled={busy} onClick={reload}>Обновить</Button>
      </Stack>
      <Filters filter={filter} onChange={setFilter} />
      {items && (
        <TableContainer component={Paper}>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>Время (UTC+5)</TableCell>
                <TableCell>Кто</TableCell>
                <TableCell>Что сделал</TableCell>
                <TableCell>Объект</TableCell>
                <TableCell>IP</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {items.map((event) => <EventRow key={event.id} event={event} />)}
              {items.length === 0 && <TableRow><TableCell colSpan={5}>Записей нет</TableCell></TableRow>}
            </TableBody>
          </Table>
        </TableContainer>
      )}
      {!items && !error && <Typography>Загрузка…</Typography>}
      <ErrorAlert error={error} onRetry={retry} />
      {items && hasMore && !error && <Button variant="outlined" disabled={busy} onClick={more}>Показать ещё</Button>}
    </Stack>
  );
}

function EventRow({ event }: { event: AuditEvent }) {
  const [open, setOpen] = useState(false);
  const lines = detailLines(event.details);
  return (
    <TableRow sx={{ verticalAlign: 'top' }}>
      <TableCell sx={{ whiteSpace: 'nowrap' }}>{formatTime(event.at)}</TableCell>
      <TableCell>
        {event.actor_name ?? 'Неизвестно'}
        {event.actor_email && <Typography variant="caption" sx={{ display: 'block' }}>{event.actor_email}</Typography>}
      </TableCell>
      <TableCell>
        {ACTIONS[event.action] ?? event.action}
        {lines.length > 0 && (
          <Button size="small" sx={{ display: 'block', p: 0, minWidth: 0 }} aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? 'Скрыть' : 'Подробности'}
          </Button>
        )}
        {open && lines.map((line) => <Typography key={line} variant="body2">{line}</Typography>)}
      </TableCell>
      <TableCell sx={{ overflowWrap: 'anywhere' }}>{objectText(event)}</TableCell>
      <TableCell>{event.ip ?? '—'}</TableCell>
    </TableRow>
  );
}

type User = { id: number; full_name: string; email: string };

function Filters({ filter, onChange }: { filter: AuditFilter; onChange: (filter: AuditFilter) => void }) {
  const { data: users, error, reload } = useLoad<User[]>('/api/admin/users');
  const actor = useMemo(() => users?.find((user) => user.id === filter.actor) ?? null, [users, filter.actor]);
  const set = (change: Partial<AuditFilter>) => onChange({ ...filter, ...change });

  return (
    <Stack spacing={2}>
      <ErrorAlert error={error} onRetry={reload} />
      <Box sx={{ display: 'grid', gap: 2, gridTemplateColumns: { xs: '1fr', sm: '1fr 1fr', md: 'repeat(3, 1fr)' } }}>
        <Autocomplete
          size="small"
          options={users ?? []}
          value={actor}
          getOptionLabel={(user) => `${user.full_name}, ${user.email}`}
          getOptionKey={(user) => user.id}
          isOptionEqualToValue={(option, value) => option.id === value.id}
          onChange={(_, user) => set({ actor: user?.id ?? null })}
          noOptionsText="Не найдено"
          renderInput={(params) => <TextField {...params} label="Участник" />}
        />
        <Choice label="Действие" all="Все действия" options={ACTIONS} value={filter.action} onChange={(action) => set({ action })} />
        <TextField type="date" size="small" label="С даты" value={filter.from} onChange={(e) => set({ from: e.target.value })} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField type="date" size="small" label="По дату" value={filter.to} onChange={(e) => set({ to: e.target.value })} slotProps={{ inputLabel: { shrink: true } }} />
        <Choice label="Объект" all="Все объекты" options={OBJECTS} value={filter.objectType} onChange={(objectType) => set({ objectType, objectId: '' })} />
        <TextField size="small" label="Номер объекта" disabled={!NUMBERED.includes(filter.objectType)} value={filter.objectId} onChange={(e) => set({ objectId: e.target.value })} />
      </Box>
      <Stack direction="row" sx={{ justifyContent: 'space-between', flexWrap: 'wrap' }}>
        <FormControlLabel
          label="Показывать продления сессии"
          control={<Switch checked={filter.refreshes} onChange={(e) => set({ refreshes: e.target.checked })} />}
        />
        <Button onClick={() => onChange(NO_FILTER)}>Сбросить фильтры</Button>
      </Stack>
    </Stack>
  );
}

type ChoiceProps = { label: string; all: string; options: Record<string, string>; value: string; onChange: (value: string) => void };

function Choice({ label, all, options, value, onChange }: ChoiceProps) {
  return (
    <TextField select size="small" label={label} value={value} onChange={(e) => onChange(e.target.value)} slotProps={{ select: { displayEmpty: true }, inputLabel: { shrink: true } }}>
      <MenuItem value="">{all}</MenuItem>
      {Object.entries(options).map(([code, title]) => <MenuItem key={code} value={code}>{title}</MenuItem>)}
    </TextField>
  );
}

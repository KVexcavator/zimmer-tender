import { useCallback, useEffect, useRef, useState } from 'react';
import { Alert, Button, Link, Paper, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, Typography } from '@mui/material';
import { Link as RouterLink } from 'react-router-dom';
import { Status } from '../Status';
import { api } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { isFailure } from '../errors/appError';
import type { AppError } from '../errors/appError';
import { usePolling } from '../polling';
import { loadHealth, partsOf, partsOfHealth } from '../system';
import type { Part, SystemStatus } from '../system';
import { formatTime } from '../time';

type Checked = { at: string; parts: Part[]; failures: number | null; error: AppError | null };

const CHECK_EVERY = 10_000;

/** Сначала общая проверка: подробный запрос без базы попадал бы в журнал сбоев при каждом повторе. */
async function check(): Promise<Checked> {
  const health = await loadHealth();
  const at = () => new Date().toISOString();
  if (health?.db !== 'ok') return { at: at(), parts: partsOfHealth(health), failures: null, error: null };
  const result = await api<SystemStatus>('/api/admin/system');
  if (result.ok) return { at: at(), parts: partsOf(result.body), failures: result.body.failures_last_day, error: null };
  // Нет прав или сессии: состояние системы тут ни при чём.
  return { at: at(), parts: isFailure(result.error) ? partsOfHealth(health) : [], failures: null, error: result.error };
}

export function System() {
  const [checked, setChecked] = useState<Checked | null>(null);
  const [busy, setBusy] = useState(false);
  /** Кнопку могли нажать во время повтора: на экране остаётся ответ на последний запрос. */
  const latest = useRef(0);

  const refresh = useCallback(async () => {
    const request = ++latest.current;
    const result = await check();
    if (request === latest.current) setChecked(result);
    return CHECK_EVERY;
  }, []);
  usePolling(refresh);

  async function reload() {
    setBusy(true);
    await refresh();
    setBusy(false);
  }

  return (
    <Stack spacing={2}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <Typography variant="h5" component="h1">Состояние системы</Typography>
        <Button disabled={busy} onClick={reload}>Проверить снова</Button>
      </Stack>
      {!checked && <Typography>Проверяем…</Typography>}
      {checked && (
        <>
          {checked.parts.length > 0 && <Summary parts={checked.parts} />}
          <Parts parts={checked.parts} />
          {checked.failures !== null && (
            <Typography>
              Сбоев за последние 24 часа: {checked.failures}.{' '}
              <Link component={RouterLink} to="/errors">Открыть журнал сбоев</Link>
            </Typography>
          )}
          <ErrorAlert error={checked.error} />
          <Typography variant="body2" color="textSecondary">Проверено {formatTime(checked.at)} (UTC+5), обновляется само каждые 10 секунд</Typography>
        </>
      )}
    </Stack>
  );
}

/** Для случая, когда не работает даже вход: показывает то, что известно без него. */
export function HealthOnly() {
  const [parts, setParts] = useState<Part[]>([]);
  useEffect(() => {
    let active = true;
    loadHealth().then((health) => { if (active) setParts(partsOfHealth(health)); });
    return () => { active = false; };
  }, []);
  return <Parts parts={parts} />;
}

function Summary({ parts }: { parts: Part[] }) {
  const broken = parts.filter((part) => part.ok === false).map((part) => part.title.toLowerCase());
  if (broken.length > 0) return <Alert severity="error">Не работает: {broken.join(', ')}</Alert>;
  if (parts.some((part) => part.ok === null)) return <Alert severity="warning">Подробности сейчас недоступны</Alert>;
  return <Alert severity="success">Всё работает</Alert>;
}

function Parts({ parts }: { parts: Part[] }) {
  if (parts.length === 0) return null;
  return (
    <TableContainer component={Paper}>
      <Table>
        <TableHead>
          <TableRow>
            <TableCell>Часть системы</TableCell>
            <TableCell>Состояние</TableCell>
            <TableCell>Подробности</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>{parts.map((part) => <PartRow key={part.service} part={part} />)}</TableBody>
      </Table>
    </TableContainer>
  );
}

function PartRow({ part: { title, ok, note, service } }: { part: Part }) {
  return (
    <TableRow>
      <TableCell>{title}</TableCell>
      <TableCell>
        {ok === null ? <Status label="Неизвестно" /> : ok ? <Status label="Работает" tone="success" /> : <Status label="Не работает" tone="error" />}
      </TableCell>
      <TableCell>
        {note}
        {ok === false && (
          <Typography variant="body2" component="div">
            Запустить: <code>docker compose up -d {service}</code><br />
            Причина: <code>docker compose logs --tail 50 {service}</code>
          </Typography>
        )}
      </TableCell>
    </TableRow>
  );
}

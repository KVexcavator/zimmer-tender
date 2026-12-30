import { useContext } from 'react';
import { Alert, AlertTitle, Box, Button, Link, Stack } from '@mui/material';
import { SessionContext } from '../session';
import { CopyButton } from './CopyButton';
import { errorDetails, errorText, isFailure } from './appError';
import type { AppError } from './appError';

type Props = {
  error: AppError | null;
  /** Что не получилось, если из текста это непонятно. */
  title?: string;
  severity?: 'error' | 'warning';
  /** Только для загрузки данных. Сохранение не повторяем: действие могло выполниться. */
  onRetry?: () => void;
};

/** Единственный способ показать ошибку на экране. Без ошибки ничего не рисует. */
export function ErrorAlert({ error, title, severity = 'error', onRetry }: Props) {
  const isAdmin = useContext(SessionContext)?.me?.role === 'admin';
  if (!error) return null;
  const failure = isFailure(error);
  return (
    <Alert
      severity={severity}
      action={failure && onRetry && <Button color="inherit" size="small" onClick={onRetry}>Повторить</Button>}
    >
      {title && <AlertTitle>{title}</AlertTitle>}
      {errorText(error)}
      {failure && isAdmin && <Details error={error} />}
    </Alert>
  );
}

function Details({ error }: { error: AppError }) {
  const lines = errorDetails(error);
  return (
    <Stack spacing={1} sx={{ mt: 1, alignItems: 'flex-start' }}>
      <Box sx={{ fontFamily: 'monospace', fontSize: 13, overflowWrap: 'anywhere', userSelect: 'text' }}>
        {lines.map(({ key, label, value }) => (
          <div key={key}>{label}: {key === 'requestId' ? <FailureLink number={value} /> : value}</div>
        ))}
      </Box>
      <CopyButton text={lines.map(({ label, value }) => `${label}: ${value}`).join('\n')} />
    </Stack>
  );
}

/** Новая вкладка: на этой могут быть несохранённые данные. */
function FailureLink({ number }: { number: string }) {
  return <Link color="inherit" href={`/errors?request=${encodeURIComponent(number)}`} target="_blank" rel="noopener">{number}</Link>;
}

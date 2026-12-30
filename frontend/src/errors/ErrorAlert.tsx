import { useContext, useState } from 'react';
import { Alert, AlertTitle, Box, Button, Stack } from '@mui/material';
import { SessionContext } from '../session';
import { clientError, errorDetails, errorText, isFailure } from './appError';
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
      {failure && isAdmin && <Details lines={errorDetails(error)} />}
    </Alert>
  );
}

function Details({ lines }: { lines: string[] }) {
  const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');

  async function copy() {
    try {
      await navigator.clipboard.writeText(lines.join('\n'));
      setState('copied');
    } catch {
      setState('failed');
    }
  }

  return (
    <Stack spacing={1} sx={{ mt: 1, alignItems: 'flex-start' }}>
      <Box sx={{ fontFamily: 'monospace', fontSize: 13, overflowWrap: 'anywhere', userSelect: 'text' }}>
        {lines.map((line) => <div key={line}>{line}</div>)}
      </Box>
      <Button color="inherit" size="small" variant="outlined" onClick={copy}>
        {state === 'copied' ? 'Скопировано' : 'Скопировать для разработчика'}
      </Button>
      {state === 'failed' && errorText(clientError('COPY_FAILED'))}
    </Stack>
  );
}

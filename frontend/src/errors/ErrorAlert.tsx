import { Alert } from '@mui/material';
import { errorText } from './appError';
import type { AppError } from './appError';

/** Единственный способ показать ошибку на экране. Без ошибки ничего не рисует. */
export function ErrorAlert({ error, severity = 'error' }: { error: AppError | null; severity?: 'error' | 'warning' }) {
  if (!error) return null;
  return <Alert severity={severity}>{errorText(error)}</Alert>;
}

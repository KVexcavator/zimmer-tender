import { Component } from 'react';
import type { ReactNode } from 'react';
import { Button, Stack } from '@mui/material';
import { ErrorAlert } from './ErrorAlert';
import { crashError } from './appError';
import type { AppError } from './appError';

type State = { error: AppError | null };

/** Ловит ошибку в коде страницы: вместо белого экрана остаются меню и сообщение. */
export class PageBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(thrown: unknown): State {
    return { error: crashError(thrown) };
  }

  render() {
    return this.state.error ? <PageCrash error={this.state.error} /> : this.props.children;
  }
}

/** Обе кнопки загружают сайт заново: после сбоя состоянию страницы верить нельзя. */
export function PageCrash({ error }: { error: AppError }) {
  return (
    <Stack spacing={2}>
      <ErrorAlert error={error} />
      <Stack direction="row" spacing={2}>
        <Button variant="contained" onClick={() => window.location.reload()}>Обновить</Button>
        <Button variant="outlined" href="/">На главную</Button>
      </Stack>
    </Stack>
  );
}

import { useEffect, useRef } from 'react';
import { Button, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle } from '@mui/material';
import { useBlocker } from 'react-router-dom';

/**
 * Предупреждает о несохранённых правках при переходе по сайту, закрытии и обновлении вкладки.
 * `dialog` нужно вывести на странице, `release` вызвать перед своим переходом после сохранения.
 */
export function useUnsaved(dirty: boolean) {
  const released = useRef(false);
  const blocker = useBlocker(({ currentLocation, nextLocation }) => (
    dirty && !released.current && currentLocation.pathname !== nextLocation.pathname
  ));

  useEffect(() => {
    if (!dirty) return;
    // Текст показывает сам браузер, свой задать нельзя.
    const warn = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [dirty]);

  const dialog = blocker.state === 'blocked' && (
    <Dialog open onClose={() => blocker.reset()}>
      <DialogTitle>Уйти без сохранения?</DialogTitle>
      <DialogContent><DialogContentText>Правки на этой странице пропадут.</DialogContentText></DialogContent>
      <DialogActions>
        <Button color="error" onClick={() => blocker.proceed()}>Уйти</Button>
        <Button variant="contained" autoFocus onClick={() => blocker.reset()}>Остаться</Button>
      </DialogActions>
    </Dialog>
  );
  return { dialog, release: () => { released.current = true; } };
}

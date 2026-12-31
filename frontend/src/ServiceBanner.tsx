import { useCallback, useState } from 'react';
import { Alert } from '@mui/material';
import { SERVICE_DOWN } from './errors/texts';
import { usePolling } from './polling';
import { loadHealth } from './system';

const CHECK_EVERY = 30_000;
const CHECK_WHEN_DOWN = 5_000;

/** Предупреждает о сбое, который случился, пока страница открыта. Исчезает сама. */
export function ServiceBanner() {
  const [down, setDown] = useState(false);
  usePolling(useCallback(async () => {
    const isDown = (await loadHealth())?.db !== 'ok';
    setDown(isDown);
    return isDown ? CHECK_WHEN_DOWN : CHECK_EVERY;
  }, []));
  return down && <Alert severity="warning" sx={{ mb: 2 }}>{SERVICE_DOWN}</Alert>;
}

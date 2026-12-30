import { useState } from 'react';
import { Button } from '@mui/material';
import { clientError, errorText } from './appError';

export function CopyButton({ text }: { text: string }) {
  const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setState('copied');
    } catch {
      setState('failed');
    }
  }

  return (
    <>
      <Button color="inherit" size="small" variant="outlined" onClick={copy}>
        {state === 'copied' ? 'Скопировано' : 'Скопировать для разработчика'}
      </Button>
      {state === 'failed' && errorText(clientError('COPY_FAILED'))}
    </>
  );
}

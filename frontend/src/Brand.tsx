import { Stack, Typography } from '@mui/material';

export function Brand() {
  return (
    <Stack direction="row" spacing={1.5} sx={{ alignItems: 'center' }}>
      <img src="/favicon.svg" alt="" width={32} height={32} />
      <Typography variant="h6" component="span">Zimmer Tender</Typography>
    </Stack>
  );
}

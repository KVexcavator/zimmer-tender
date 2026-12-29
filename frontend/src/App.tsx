import { useEffect, useState } from 'react';
import { Box, Card, CardContent, Chip, Container, Stack, Typography } from '@mui/material';
import './App.css';
import { formatTiyn, parseTenge } from './money';

type Health = {
  api: 'ok' | 'error';
  db: 'ok' | 'error';
  s3: 'ok' | 'error';
};

function App() {
  const [health, setHealth] = useState<Health | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    fetch('/api/health')
      .then(async (response) => ({ response, body: await response.json() }))
      .then(({ body }) => setHealth(body as Health))
      .catch(() => setHealth({ api: 'error', db: 'error', s3: 'error' }))
      .finally(() => setLoading(false));
  }, []);

  const statusChip = (name: string, status?: 'ok' | 'error') => (
    <Chip label={`${name}: ${loading ? 'проверка...' : status ?? 'недоступно'}`} color={status === 'ok' ? 'success' : 'error'} />
  );

  return (
    <Container maxWidth="md" sx={{ py: 6 }}>
      <Stack spacing={3}>
        <Box>
          <Typography variant="h3" component="h1">Zimmer Tender</Typography>
          <Typography color="text.secondary">Каркас тендерной площадки · Шаг 1</Typography>
        </Box>
        <Card>
          <CardContent>
            <Typography variant="h6" gutterBottom>Состояние системы</Typography>
            <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap' }}>
              {statusChip('API', health?.api)}
              {statusChip('База данных', health?.db)}
              {statusChip('S3', health?.s3)}
            </Stack>
          </CardContent>
        </Card>
        <Card>
          <CardContent>
            <Typography variant="h6" gutterBottom>Проверка тиынов</Typography>
            <Typography>{formatTiyn(125000050)} · код {parseTenge('1 250 000,50')}</Typography>
          </CardContent>
        </Card>
      </Stack>
    </Container>
  );
}

export default App;

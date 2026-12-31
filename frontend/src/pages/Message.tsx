import { Button, Card, CardContent, Stack, Typography } from '@mui/material';
import { Link } from 'react-router-dom';
import { Page } from '../Page';

/** Страница из заголовка и пояснения: нет доступа, не найдено. */
export function Message({ title, text }: { title: string; text: string }) {
  return (
    <Page title={title} narrow>
      <Card>
        <CardContent>
          <Stack spacing={2} sx={{ alignItems: 'flex-start' }}>
            <Typography>{text}</Typography>
            <Button component={Link} to="/" variant="outlined">На главную</Button>
          </Stack>
        </CardContent>
      </Card>
    </Page>
  );
}

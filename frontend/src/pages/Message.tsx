import { Button, Stack, Typography } from '@mui/material';
import { Link } from 'react-router-dom';

/** Страница из заголовка и пояснения: нет доступа, не найдено, в разработке. */
export function Message({ title, text }: { title: string; text: string }) {
  return (
    <Stack spacing={2} sx={{ alignItems: 'flex-start' }}>
      <Typography variant="h5" component="h1">{title}</Typography>
      <Typography>{text}</Typography>
      <Button component={Link} to="/" variant="outlined">На главную</Button>
    </Stack>
  );
}

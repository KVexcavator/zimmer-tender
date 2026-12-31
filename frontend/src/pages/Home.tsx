import { Box, Button, Card, CardActionArea, CardContent, Stack, Typography } from '@mui/material';
import { Link } from 'react-router-dom';
import { Empty, Page } from '../Page';
import { SupplierStatusLabel } from '../Status';
import { SupplierNotice } from '../SupplierNotice';
import { HINTS, ROLE_LABELS, menuFor } from '../access';
import type { MenuItem } from '../access';
import { ErrorAlert } from '../errors/ErrorAlert';
import { PAGE_ICONS } from '../pageIcons';
import { useSession } from '../session';
import type { Supplier } from '../supplier';
import { TONES } from '../theme';
import { useLoad } from '../useLoad';

export function Home() {
  const { me } = useSession();
  const { data: supplier, error, reload } = useLoad<Supplier>(me?.role === 'supplier' ? '/api/supplier/profile' : null);

  if (!me) return null;
  const entries = menuFor(me);
  const single = entries.flatMap((entry) => (entry.pages || entry.path === '/' ? [] : [entry]));
  const groups = entries.flatMap((entry) => (entry.pages ? [entry] : []));
  return (
    <Page title={`Добро пожаловать, ${me.full_name}`} hint={`Роль: ${ROLE_LABELS[me.role]}`} status={supplier && <SupplierStatusLabel status={supplier.status} />}>
      <ErrorAlert error={error} onRetry={reload} />
      {supplier && (
        <SupplierNotice
          supplier={supplier}
          action={<Button component={Link} to="/profile" color="inherit" size="small">{supplier.status === 'incomplete' ? 'Заполнить' : 'Исправить'}</Button>}
        />
      )}
      {single.length > 0 && <Cards pages={single} />}
      {groups.map(({ title, pages }) => (
        <Stack key={title} component="section" spacing={1.5}>
          <Typography variant="h6" component="h2">{title}</Typography>
          <Cards pages={pages} />
        </Stack>
      ))}
      {entries.length === 1 && <Empty title="Разделов для вашей роли пока нет" text="Они появятся здесь вместе с тендерами." />}
    </Page>
  );
}

function Cards({ pages }: { pages: MenuItem[] }) {
  return (
    <Box sx={{ display: 'grid', gap: 2, gridTemplateColumns: { xs: '1fr', sm: '1fr 1fr', lg: 'repeat(3, 1fr)' } }}>
      {pages.map(({ path, title }) => {
        const Icon = PAGE_ICONS[path];
        return (
          <Card key={path}>
            <CardActionArea component={Link} to={path} sx={{ height: '100%' }}>
              <CardContent sx={{ display: 'flex', gap: 2, height: '100%' }}>
                <Box sx={{ width: 44, height: 44, flexShrink: 0, display: 'grid', placeItems: 'center', borderRadius: 3, bgcolor: TONES.info.background, color: TONES.info.text }}><Icon /></Box>
                <Box>
                  <Typography variant="subtitle1" component="div">{title}</Typography>
                  <Typography variant="body2" color="textSecondary">{HINTS[path]}</Typography>
                </Box>
              </CardContent>
            </CardActionArea>
          </Card>
        );
      })}
    </Box>
  );
}

import { AppBar, Box, Button, Container, Toolbar, Typography } from '@mui/material';
import { NavLink, Outlet, useLocation } from 'react-router-dom';
import { ServiceBanner } from './ServiceBanner';
import { UserMenu } from './UserMenu';
import { menuFor } from './access';
import { ErrorAlert } from './errors/ErrorAlert';
import { PageBoundary } from './errors/PageBoundary';
import { LOGOUT_FAILED } from './errors/texts';
import { useRequest } from './errors/useForm';
import { useSession } from './session';

export function Layout() {
  const { me, logout } = useSession();
  const { pathname } = useLocation();
  const { busy, error, run } = useRequest();
  return (
    <>
      <AppBar position="static">
        <Toolbar sx={{ gap: 1, flexWrap: 'wrap' }}>
          <Typography variant="h6" sx={{ mr: 2 }}>Zimmer Tender</Typography>
          <Box component="nav" sx={{ display: 'flex', flexWrap: 'wrap', flexGrow: 1 }}>
            {menuFor(me).map((page) => (
              <Button
                key={page.path}
                component={NavLink}
                to={page.path}
                end
                color="inherit"
                sx={{ px: 0.75, minWidth: 0, '&.active': { textDecoration: 'underline' } }}
              >
                {page.title}
              </Button>
            ))}
          </Box>
          {me && <UserMenu me={me} busy={busy} onLogout={() => run(logout())} />}
        </Toolbar>
      </AppBar>
      <Container maxWidth="md" sx={{ py: 4 }}>
        {me && error && <Box sx={{ mb: 2 }}><ErrorAlert title={LOGOUT_FAILED} error={error} /></Box>}
        {/* На странице состояния видно больше, полоса там лишняя. */}
        {pathname !== '/status' && <ServiceBanner />}
        <PageBoundary key={pathname}><Outlet /></PageBoundary>
      </Container>
    </>
  );
}

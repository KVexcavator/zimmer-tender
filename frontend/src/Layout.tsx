import { AppBar, Box, Button, Container, Toolbar, Typography } from '@mui/material';
import { NavLink, Outlet, useLocation } from 'react-router-dom';
import { ROLE_LABELS, menuFor } from './access';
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
                sx={{ '&.active': { textDecoration: 'underline' } }}
              >
                {page.title}
              </Button>
            ))}
          </Box>
          {me && (
            <>
              <Typography variant="body2">{me.full_name} · {ROLE_LABELS[me.role]}</Typography>
              {!me.must_change_password && (
                <Button component={NavLink} to="/password" color="inherit">Сменить пароль</Button>
              )}
              <Button color="inherit" disabled={busy} onClick={() => run(logout())}>Выйти</Button>
            </>
          )}
        </Toolbar>
      </AppBar>
      <Container maxWidth="md" sx={{ py: 4 }}>
        {me && error && <Box sx={{ mb: 2 }}><ErrorAlert title={LOGOUT_FAILED} error={error} /></Box>}
        <PageBoundary key={pathname}><Outlet /></PageBoundary>
      </Container>
    </>
  );
}

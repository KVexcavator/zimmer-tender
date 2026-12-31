import { useState } from 'react';
import MenuIcon from '@mui/icons-material/Menu';
import { AppBar, Box, Container, IconButton, Toolbar } from '@mui/material';
import { Outlet, useLocation } from 'react-router-dom';
import { Brand } from './Brand';
import { MainMenu } from './MainMenu';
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
  const [menuOpen, setMenuOpen] = useState(false);
  // Пусто у гостя и до смены временного пароля.
  const entries = menuFor(me);
  const hasMenu = entries.length > 0;
  return (
    <Box sx={{ display: 'flex', minHeight: '100vh' }}>
      {hasMenu && <MainMenu entries={entries} open={menuOpen} onClose={() => setMenuOpen(false)} />}
      <Box sx={{ flexGrow: 1, minWidth: 0 }}>
        {/* На странице входа название уже есть в карточке. */}
        {pathname !== '/login' && (
          <AppBar position="static" color="inherit" elevation={0} sx={{ borderBottom: 1, borderColor: 'divider' }}>
            <Toolbar sx={{ gap: 1 }}>
              {hasMenu && (
                <IconButton edge="start" aria-label="Открыть меню" aria-expanded={menuOpen} onClick={() => setMenuOpen(true)} sx={{ display: { md: 'none' } }}>
                  <MenuIcon />
                </IconButton>
              )}
              <Box sx={{ flexGrow: 1 }}>{!hasMenu && <Brand />}</Box>
              {me && <UserMenu me={me} busy={busy} onLogout={() => run(logout())} />}
            </Toolbar>
          </AppBar>
        )}
        <Container component="main" maxWidth="lg" sx={{ py: 4 }}>
          {me && error && <Box sx={{ mb: 2 }}><ErrorAlert title={LOGOUT_FAILED} error={error} /></Box>}
          {/* На странице состояния видно больше, полоса там лишняя. */}
          {pathname !== '/status' && <ServiceBanner />}
          <PageBoundary key={pathname}><Outlet /></PageBoundary>
        </Container>
      </Box>
    </Box>
  );
}

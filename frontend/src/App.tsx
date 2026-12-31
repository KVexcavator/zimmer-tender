import type { ReactNode } from 'react';
import { Container, Stack, Typography } from '@mui/material';
import { Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { Layout } from './Layout';
import { PAGES, access } from './access';
import type { PagePath } from './access';
import { ErrorAlert } from './errors/ErrorAlert';
import { Audit } from './pages/Audit';
import { Categories } from './pages/Categories';
import { Failures } from './pages/Failures';
import { Home } from './pages/Home';
import { Login } from './pages/Login';
import { Message } from './pages/Message';
import { Password } from './pages/Password';
import { PlatformSettings } from './pages/PlatformSettings';
import { Profile } from './pages/Profile';
import { SupplierCard } from './pages/SupplierCard';
import { Suppliers } from './pages/Suppliers';
import { HealthOnly, System } from './pages/System';
import { TenderTypeEditor } from './pages/TenderTypeEditor';
import { TenderTypes } from './pages/TenderTypes';
import { Users } from './pages/Users';
import { useSession } from './session';

const ELEMENTS: Record<PagePath, ReactNode> = {
  '/': <Home />,
  '/profile': <Profile />,
  '/suppliers': <Suppliers />,
  '/suppliers/:id': <SupplierCard />,
  '/users': <Users />,
  '/tender-types': <TenderTypes />,
  '/tender-types/:id': <TenderTypeEditor />,
  '/categories': <Categories />,
  '/settings': <PlatformSettings />,
  '/audit': <Audit />,
  '/errors': <Failures />,
  '/status': <System />,
  '/password': <Password />,
};

function Guard({ path }: { path: PagePath }) {
  const { me, loggedOut } = useSession();
  const from = useLocation().pathname;
  switch (access(me, path)) {
    case 'login': return <Navigate to="/login" state={loggedOut ? null : { from }} replace />;
    case 'password': return <Navigate to="/password" replace />;
    case 'forbidden': return <Message title="Нет доступа" text="Эта страница недоступна для вашей роли." />;
    case 'ok': return ELEMENTS[path];
  }
}

export default function App() {
  const { loading, startError, connect } = useSession();
  const { pathname } = useLocation();
  if (loading) return <Typography sx={{ p: 4 }}>Загрузка…</Typography>;
  if (startError) {
    return (
      <Container maxWidth={pathname === '/status' ? 'md' : 'sm'} sx={{ py: 4 }}>
        <Stack spacing={2}>
          <ErrorAlert error={startError} onRetry={connect} />
          {pathname === '/status' && <HealthOnly />}
        </Stack>
      </Container>
    );
  }
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route path="/login" element={<Login />} />
        {PAGES.map(({ path }) => <Route key={path} path={path} element={<Guard path={path} />} />)}
        <Route path="*" element={<Message title="Страница не найдена" text="Проверьте адрес." />} />
      </Route>
    </Routes>
  );
}

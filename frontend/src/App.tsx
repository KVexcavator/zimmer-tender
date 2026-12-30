import type { ReactNode } from 'react';
import { Container, Typography } from '@mui/material';
import { Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { Layout } from './Layout';
import { PAGES, access } from './access';
import type { PagePath } from './access';
import { ErrorAlert } from './errors/ErrorAlert';
import { Audit } from './pages/Audit';
import { Failures } from './pages/Failures';
import { Home } from './pages/Home';
import { Login } from './pages/Login';
import { Message } from './pages/Message';
import { Password } from './pages/Password';
import { Profile } from './pages/Profile';
import { SupplierCard } from './pages/SupplierCard';
import { Suppliers } from './pages/Suppliers';
import { Users } from './pages/Users';
import { useSession } from './session';

const ELEMENTS: Record<PagePath, ReactNode> = {
  '/': <Home />,
  '/profile': <Profile />,
  '/suppliers': <Suppliers />,
  '/suppliers/:id': <SupplierCard />,
  '/users': <Users />,
  '/audit': <Audit />,
  '/errors': <Failures />,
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
  if (loading) return <Typography sx={{ p: 4 }}>Загрузка…</Typography>;
  if (startError) return <Container maxWidth="sm" sx={{ py: 4 }}><ErrorAlert error={startError} onRetry={connect} /></Container>;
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

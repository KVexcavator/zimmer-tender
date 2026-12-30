import type { ReactNode } from 'react';
import { Typography } from '@mui/material';
import { Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { Layout } from './Layout';
import { PAGES, access } from './access';
import type { PagePath } from './access';
import { Home } from './pages/Home';
import { Login } from './pages/Login';
import { Message } from './pages/Message';
import { Password } from './pages/Password';
import { useSession } from './session';

const IN_PROGRESS = 'Страница в разработке.';

const ELEMENTS: Record<PagePath, ReactNode> = {
  '/': <Home />,
  '/profile': <Message title="Мой профиль" text={IN_PROGRESS} />,
  '/suppliers': <Message title="Поставщики" text={IN_PROGRESS} />,
  '/users': <Message title="Пользователи" text={IN_PROGRESS} />,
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
  const { loading } = useSession();
  if (loading) return <Typography sx={{ p: 4 }}>Загрузка…</Typography>;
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

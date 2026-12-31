import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { RouterProvider, createBrowserRouter } from 'react-router-dom';
import { CssBaseline, ThemeProvider } from '@mui/material';
import '@fontsource-variable/golos-text';
import './index.css';
import App from './App.tsx';
import { PageBoundary } from './errors/PageBoundary';
import { SessionProvider } from './session';
import { theme } from './theme';

// Маршруты описаны в App. Роутер с данными нужен ради предупреждения о несохранённых правках.
const router = createBrowserRouter([{
  path: '*',
  element: <SessionProvider><PageBoundary><App /></PageBoundary></SessionProvider>,
}]);

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ThemeProvider theme={theme}>
      <CssBaseline />
      <RouterProvider router={router} />
    </ThemeProvider>
  </StrictMode>,
);

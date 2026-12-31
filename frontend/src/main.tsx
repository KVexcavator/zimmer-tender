import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { RouterProvider, createBrowserRouter } from 'react-router-dom';
import { CssBaseline, ThemeProvider, createTheme } from '@mui/material';
import './index.css';
import App from './App.tsx';
import { PageBoundary } from './errors/PageBoundary';
import { SessionProvider } from './session';

const theme = createTheme({
  palette: { primary: { main: '#1976d2' }, background: { default: '#f5f7fb' } },
  shape: { borderRadius: 10 },
});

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

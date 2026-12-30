import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { BrowserRouter } from 'react-router-dom';
import { CssBaseline, ThemeProvider, createTheme } from '@mui/material';
import './index.css';
import App from './App.tsx';
import { PageBoundary } from './errors/PageBoundary';
import { SessionProvider } from './session';

const theme = createTheme({
  palette: { primary: { main: '#1976d2' }, background: { default: '#f5f7fb' } },
  shape: { borderRadius: 10 },
});

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <BrowserRouter>
      <ThemeProvider theme={theme}>
        <CssBaseline />
        <SessionProvider><PageBoundary><App /></PageBoundary></SessionProvider>
      </ThemeProvider>
    </BrowserRouter>
  </StrictMode>,
);

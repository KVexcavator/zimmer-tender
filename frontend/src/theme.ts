/** Всё оформление площадки: цвета, шрифт, форма карточек, кнопок и таблиц. */
import { createTheme } from '@mui/material/styles';

/** Окраска статусов: светлый фон, рамка и тёмный текст того же оттенка. */
export const TONES = {
  neutral: { background: '#f1f4f8', border: '#c9d2de', text: '#4a5870' },
  info: { background: '#e5f3fb', border: '#8cc8ea', text: '#005f99' },
  success: { background: '#e4f8ee', border: '#82d6ac', text: '#0b6b42' },
  warning: { background: '#fff4e0', border: '#f3c678', text: '#8a4b00' },
  error: { background: '#fdebea', border: '#f2a9a4', text: '#a8231c' },
} as const;

export type Tone = keyof typeof TONES;

const CARD_SHADOW = '0 1px 3px rgb(28 45 80 / 0.06), 0 6px 20px rgb(28 45 80 / 0.06)';

export const theme = createTheme({
  palette: {
    primary: { main: '#0074ba' },
    info: { main: '#0077a8' },
    success: { main: '#13804f' },
    warning: { main: '#b04e00' },
    error: { main: '#c62f27' },
    background: { default: '#f0f5f9' },
    text: { primary: '#1c2536', secondary: '#56657f' },
    divider: '#e3e9f1',
  },
  shape: { borderRadius: 10 },
  typography: {
    fontFamily: '"Golos Text Variable", "Segoe UI", Roboto, Arial, sans-serif',
    h4: { fontWeight: 600, fontSize: 'clamp(1.375rem, 1.1rem + 1.2vw, 1.75rem)' },
    h5: { fontWeight: 600 },
    h6: { fontWeight: 600 },
    subtitle1: { fontWeight: 600 },
    subtitle2: { fontWeight: 600 },
    button: { fontWeight: 500, textTransform: 'none' },
  },
  components: {
    MuiButton: { defaultProps: { disableElevation: true } },
    MuiPaper: { styleOverrides: { elevation1: { boxShadow: CARD_SHADOW } } },
    MuiCard: { styleOverrides: { root: { borderRadius: 18 } } },
    MuiCardContent: { styleOverrides: { root: ({ theme }) => ({ '&, &:last-child': { padding: 16, [theme.breakpoints.up('sm')]: { padding: 24 } } }) } },
    MuiTableContainer: { styleOverrides: { root: { borderRadius: 18 } } },
    MuiTableCell: {
      styleOverrides: {
        // Свой цвет линии: стандартный почти не виден.
        root: ({ theme }) => ({ borderBottomColor: theme.palette.divider, [theme.breakpoints.down('sm')]: { paddingInline: 10 }, [theme.breakpoints.up('sm')]: { '&:first-of-type': { paddingLeft: 24 }, '&:last-of-type': { paddingRight: 24 } } }),
        head: ({ theme }) => ({ fontWeight: 600, color: theme.palette.text.secondary }),
      },
    },
    MuiTableRow: { styleOverrides: { root: { 'tbody &:last-child > td': { borderBottom: 0 } } } },
    MuiListItemButton: {
      styleOverrides: {
        root: ({ theme }) => ({
          borderRadius: 12,
          padding: '4px 12px',
          marginBlock: 1,
          '&.Mui-selected, &.Mui-selected:hover': {
            backgroundColor: TONES.info.background,
            color: TONES.info.text,
            '& .MuiListItemIcon-root': { color: 'inherit' },
            '& .MuiListItemText-primary': { fontWeight: 600 },
          },
          '&.Mui-focusVisible': { outline: `2px solid ${theme.palette.primary.main}`, outlineOffset: -2 },
        }),
      },
    },
    MuiListItemIcon: { styleOverrides: { root: { minWidth: 38 } } },
    MuiOutlinedInput: { styleOverrides: { root: ({ theme }) => ({ backgroundColor: theme.palette.background.paper }) } },
    MuiDialog: { styleOverrides: { paper: { borderRadius: 18 } } },
    MuiDialogTitle: { styleOverrides: { root: { fontWeight: 600 } } },
    MuiDialogActions: { styleOverrides: { root: { padding: '8px 24px 20px' } } },
  },
});

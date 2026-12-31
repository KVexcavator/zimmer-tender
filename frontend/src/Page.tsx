import type { ReactNode } from 'react';
import ArrowBack from '@mui/icons-material/ArrowBack';
import { Box, Button, Card, CardContent, Stack, TableCell, Typography } from '@mui/material';
import { Link } from 'react-router-dom';

type Props = {
  title: string;
  /** Одна строка: зачем нужна страница. */
  hint?: string;
  back?: { to: string; title: string };
  status?: ReactNode;
  /** Главная кнопка страницы, стоит справа от заголовка. */
  action?: ReactNode;
  /** Для форм: строки не растягиваются на всю ширину. */
  narrow?: boolean;
  children?: ReactNode;
};

/** Каркас любого экрана: заголовок с пояснением и действием, под ним содержимое. */
export function Page({ title, hint, back, status, action, narrow, children }: Props) {
  return (
    <Stack spacing={3} sx={{ maxWidth: narrow ? 640 : undefined }}>
      <Box>
        {back && <Button component={Link} to={back.to} size="small" startIcon={<ArrowBack />} sx={{ mb: 1, ml: -0.5 }}>{back.title}</Button>}
        <Stack direction="row" sx={{ gap: 2, flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between' }}>
          <Box sx={{ flex: '1 1 260px', minWidth: 0 }}>
            <Stack direction="row" sx={{ columnGap: 2, rowGap: 1, flexWrap: 'wrap', alignItems: 'center' }}>
              <Typography variant="h4" component="h1" sx={{ minWidth: 0, overflowWrap: 'anywhere' }}>{title}</Typography>
              {status}
            </Stack>
            {hint && <Typography color="textSecondary" sx={{ mt: 0.5 }}>{hint}</Typography>}
          </Box>
          {action}
        </Stack>
      </Box>
      {children}
    </Stack>
  );
}

export function Loading() {
  return <Typography color="textSecondary">Загрузка…</Typography>;
}

/** Пустой список: что здесь появится и что для этого сделать. */
export function Empty({ title, text }: { title: string; text?: string }) {
  return (
    <Card>
      <CardContent sx={{ py: 5, textAlign: 'center' }}>
        <Typography variant="subtitle1">{title}</Typography>
        {text && <Typography color="textSecondary" sx={{ textWrap: 'balance' }}>{text}</Typography>}
      </CardContent>
    </Card>
  );
}

/** Ячейка с текстом от людей. Ширины хватает обычному слову, рвётся только очень длинное. */
export function TextCell({ children }: { children: ReactNode }) {
  return <TableCell><Box sx={{ minWidth: 130, overflowWrap: 'anywhere' }}>{children}</Box></TableCell>;
}

/** Кнопки строки таблицы: в один ряд, на телефоне столбиком. */
export function ActionsCell({ children }: { children: ReactNode }) {
  return <TableCell sx={{ whiteSpace: { sm: 'nowrap' } }}>{children}</TableCell>;
}

/** Вторая строка ячейки: почта, пояснение. */
export function Note({ children }: { children: ReactNode }) {
  return <Typography variant="body2" color="textSecondary" sx={{ fontSize: 13 }}>{children}</Typography>;
}

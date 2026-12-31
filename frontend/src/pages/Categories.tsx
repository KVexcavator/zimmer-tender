import { useState } from 'react';
import type { FormEvent } from 'react';
import { Button, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle, Paper, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField } from '@mui/material';
import { ActionsCell, Empty, Loading, Page, TextCell } from '../Page';
import { Status } from '../Status';
import { HINTS } from '../access';
import { api } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { useForm, useRequest } from '../errors/useForm';
import { useLoad } from '../useLoad';

const URL = '/api/admin/categories';

type Category = { id: number; title: string; is_active: boolean };
type Action = { kind: 'create' } | { kind: 'edit' | 'toggle'; category: Category };

export function Categories() {
  const { data: categories, error, reload } = useLoad<Category[]>(URL);
  const [action, setAction] = useState<Action | null>(null);

  const close = () => setAction(null);
  const done = () => { close(); reload(); };

  return (
    <Page title="Категории закупок" hint={HINTS['/categories']} action={<Button variant="contained" onClick={() => setAction({ kind: 'create' })}>Добавить</Button>}>
      <ErrorAlert error={error} onRetry={reload} />
      {!categories && !error && <Loading />}
      {categories?.length === 0 && <Empty title="Категорий пока нет" text="Добавьте первую: менеджер выберет её при создании тендера." />}
      {categories && categories.length > 0 && (
        <TableContainer component={Paper}>
          <Table>
            <TableHead>
              <TableRow>
                <TableCell>Название</TableCell>
                <TableCell>Состояние</TableCell>
                <TableCell>Действия</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {categories.map((category) => (
                <TableRow key={category.id}>
                  <TextCell>{category.title}</TextCell>
                  <TableCell>{category.is_active ? <Status label="Активна" tone="success" /> : <Status label="Отключена" />}</TableCell>
                  <ActionsCell>
                    <Button size="small" onClick={() => setAction({ kind: 'edit', category })}>Переименовать</Button>
                    <Button size="small" color={category.is_active ? 'error' : 'success'} onClick={() => setAction({ kind: 'toggle', category })}>
                      {category.is_active ? 'Отключить' : 'Включить'}
                    </Button>
                  </ActionsCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </TableContainer>
      )}
      {action?.kind === 'create' && <TitleDialog category={null} onClose={close} onDone={done} />}
      {action?.kind === 'edit' && <TitleDialog category={action.category} onClose={close} onDone={done} />}
      {action?.kind === 'toggle' && <ToggleDialog category={action.category} onClose={close} onDone={done} />}
    </Page>
  );
}

type DialogProps<C> = { category: C; onClose: () => void; onDone: () => void };

const patch = (id: number, change: Partial<Category>) => api(`${URL}/${id}`, { method: 'PATCH', body: JSON.stringify(change) });

function TitleDialog({ category, onClose, onDone }: DialogProps<Category | null>) {
  const { busy, error, run, values: { title }, field } = useForm({ title: category?.title ?? '' });

  function submit(event: FormEvent) {
    event.preventDefault();
    return run(category ? patch(category.id, { title }) : api(URL, { method: 'POST', body: JSON.stringify({ title }) }), onDone);
  }

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <form noValidate onSubmit={submit}>
        <DialogTitle>{category ? 'Переименовать категорию' : 'Новая категория'}</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            <ErrorAlert error={error} />
            <TextField required autoFocus label="Название" {...field('title')} />
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Отмена</Button>
          <Button type="submit" variant="contained" disabled={busy}>{category ? 'Сохранить' : 'Создать'}</Button>
        </DialogActions>
      </form>
    </Dialog>
  );
}

function ToggleDialog({ category, onClose, onDone }: DialogProps<Category>) {
  const { busy, error, run } = useRequest();
  const { id, title, is_active } = category;
  return (
    <Dialog open onClose={onClose}>
      <DialogTitle sx={{ overflowWrap: 'anywhere' }}>{is_active ? 'Отключить' : 'Включить'}: {title}?</DialogTitle>
      <DialogContent>
        <Stack spacing={2}>
          <ErrorAlert error={error} />
          <DialogContentText>
            {is_active ? 'Выбрать категорию для нового тендера будет нельзя. Включить её можно в любой момент.' : 'Категорию снова можно будет выбирать для новых тендеров.'}
          </DialogContentText>
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Отмена</Button>
        <Button variant="contained" color={is_active ? 'error' : 'success'} disabled={busy} onClick={() => run(patch(id, { is_active: !is_active }), onDone)}>Подтвердить</Button>
      </DialogActions>
    </Dialog>
  );
}

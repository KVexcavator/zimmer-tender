import { useEffect, useState } from 'react';
import type { FormEvent, ReactNode } from 'react';
import ArrowDownward from '@mui/icons-material/ArrowDownward';
import ArrowUpward from '@mui/icons-material/ArrowUpward';
import DeleteOutlined from '@mui/icons-material/DeleteOutlined';
import { Alert, Box, Button, Card, CardContent, Divider, FormControlLabel, FormHelperText, IconButton, MenuItem, Paper, Stack, Switch, TextField, Typography } from '@mui/material';
import { useNavigate, useParams } from 'react-router-dom';
import { Loading, Page } from '../Page';
import { TenderTypePreview } from '../TenderTypePreview';
import { Status } from '../Status';
import { api } from '../api';
import { ErrorAlert } from '../errors/ErrorAlert';
import { fieldText } from '../errors/appError';
import { useRequest } from '../errors/useForm';
import { KINDS, STAGES, VISIBILITY, isScored, move, newCriterion, newDocument, newField, newItem, newStage, toDraft, toSettings, weightText, weightTotal, withKind, withStage } from '../tenderType';
import type { Draft, FieldDraft, FieldKind, StageDraft, StageKind, TenderType, VisibleTo } from '../tenderType';
import { useLoad } from '../useLoad';
import { useUnsaved } from '../useUnsaved';
import { Message } from './Message';

const LIST = '/tender-types';
const BACK = { to: LIST, title: 'Все типы' };

export function TenderTypeEditor() {
  const { id } = useParams();
  const isNew = id === 'new';
  const { data: types, error, reload } = useLoad<TenderType[]>(isNew ? null : '/api/admin/tender-types');

  if (isNew) return <Editor type={null} />;
  if (!types) return <Page title="Тип тендера" back={BACK}>{error ? <ErrorAlert error={error} onRetry={reload} /> : <Loading />}</Page>;
  const type = types.find((item) => String(item.id) === id);
  return type ? <Editor type={type} /> : <Message title="Тип тендера не найден" text="Проверьте адрес." />;
}

/** Текст ошибки сервера по пути, например `settings.fields.0.title`. */
type Problem = (path: string) => string | undefined;
/** `reordered`: строки добавлены, убраны или переставлены, и прежние номера в ошибках неверны. */
type SetList<T> = (list: T[], reordered: boolean) => void;

function Editor({ type }: { type: TenderType | null }) {
  const navigate = useNavigate();
  const [draft, setDraft] = useState(() => toDraft(type));
  const [initial] = useState(() => bodyOf(draft));
  const [preview, setPreview] = useState(false);
  const { busy, error, setError, run } = useRequest();
  const dirty = bodyOf(draft) !== initial;
  const unsaved = useUnsaved(dirty);
  const problem: Problem = (path) => fieldText(error, path);

  // Форма длинная: ошибка может быть далеко от кнопки.
  useEffect(() => {
    if (error) document.querySelector('form .Mui-error')?.scrollIntoView({ block: 'center' });
  }, [error]);

  const edit = (change: Partial<Draft>, reordered = false) => {
    if (reordered) setError(null);
    setDraft((current) => ({ ...current, ...change }));
  };

  function submit(event: FormEvent) {
    event.preventDefault();
    const { title, is_active } = draft;
    const settings = toSettings(draft);
    const request = type
      ? api<TenderType>(`/api/admin/tender-types/${type.id}`, { method: 'PUT', body: JSON.stringify({ title, is_active, version: type.version, settings }) })
      : api<TenderType>('/api/admin/tender-types', { method: 'POST', body: JSON.stringify({ title, settings }) });
    return run(request, (saved) => {
      unsaved.release();
      navigate(LIST, { state: { saved: `Тип «${saved.title}» сохранён, версия ${saved.version}` } });
    });
  }

  return (
    <Page title={type ? type.title : 'Новый тип тендера'} back={BACK} status={type && <Status label={`Версия ${type.version}`} />}>
      <Stack component="form" noValidate spacing={3} onSubmit={submit}>
        <Section title="Общее">
          <TextField required label="Название" value={draft.title} onChange={(e) => edit({ title: e.target.value })} {...hint(problem('title'))} />
          <TextField multiline label="Пояснение для менеджера" value={draft.description} onChange={(e) => edit({ description: e.target.value })} helperText="Когда выбирать этот тип" />
          {type && (
            <FormControlLabel
              label="Активен: по этому типу можно создавать тендеры"
              control={<Switch checked={draft.is_active} onChange={(e) => edit({ is_active: e.target.checked })} />}
            />
          )}
        </Section>

        <Stages stages={draft.stages} problem={problem} onChange={(stages, reordered) => edit({ stages }, reordered)} />
        <Fields fields={draft.fields} stages={draft.stages} problem={problem} onChange={(fields, reordered) => edit({ fields }, reordered)} />

        <Paper sx={{ p: 2, position: 'sticky', bottom: 8, zIndex: 1 }} elevation={4}>
          <Stack spacing={2}>
            <ErrorAlert error={error} />
            {type && error?.code === 'TENDER_TYPE_CHANGED' && (
              <Alert severity="info" action={<Button size="small" color="inherit" href={`${LIST}/${type.id}`} target="_blank" rel="noopener">Открыть новую версию</Button>}>
                Ваши правки остались на этой странице. Новая версия откроется в отдельной вкладке, перенесите их туда.
              </Alert>
            )}
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
              <Button type="submit" variant="contained" disabled={busy || (type !== null && !dirty)}>{type ? 'Сохранить' : 'Создать'}</Button>
              <Button onClick={() => setPreview(true)}>Предпросмотр</Button>
              <WeightTotal stages={draft.stages} />
            </Stack>
          </Stack>
        </Paper>
        {preview && <TenderTypePreview settings={toSettings(draft)} onClose={() => setPreview(false)} />}
        {unsaved.dialog}
      </Stack>
    </Page>
  );
}

const bodyOf = (draft: Draft) => JSON.stringify([draft.title, draft.is_active, toSettings(draft)]);
const hint = (text: string | undefined, usual?: string) => ({ error: text !== undefined, helperText: text ?? usual });

function WeightTotal({ stages }: { stages: StageDraft[] }) {
  const total = weightTotal(stages);
  return <Status label={weightText(total)} tone={total === 100 ? 'success' : 'warning'} />;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Card component="section">
      <CardContent>
        <Stack spacing={2}>
          <Typography variant="h6" component="h2">{title}</Typography>
          {children}
        </Stack>
      </CardContent>
    </Card>
  );
}

function ProblemText({ text }: { text: string | undefined }) {
  return text ? <FormHelperText error>{text}</FormHelperText> : null;
}

/** Правка списка: каждая строка меняет себя, порядок или удаляется. */
function actions<T>(list: T[], onChange: SetList<T>) {
  return {
    set: (index: number, change: Partial<T>) => onChange(list.map((item, i) => (i === index ? { ...item, ...change } : item)), false),
    add: (item: T) => onChange([...list, item], true),
    move: (index: number, step: -1 | 1) => onChange(move(list, index, step), true),
    remove: (index: number) => onChange(list.filter((_, i) => i !== index), true),
  };
}

type RowButtonsProps = { name: string; index: number; count: number; onMove: (index: number, step: -1 | 1) => void; onRemove: (index: number) => void };

function RowButtons({ name, index, count, onMove, onRemove }: RowButtonsProps) {
  return (
    <Stack direction="row" sx={{ flexShrink: 0 }}>
      <IconButton disabled={index === 0} aria-label={`Выше: ${name}`} title="Выше" onClick={() => onMove(index, -1)}><ArrowUpward fontSize="small" /></IconButton>
      <IconButton disabled={index === count - 1} aria-label={`Ниже: ${name}`} title="Ниже" onClick={() => onMove(index, 1)}><ArrowDownward fontSize="small" /></IconButton>
      <IconButton color="error" aria-label={`Удалить: ${name}`} title="Удалить" onClick={() => onRemove(index)}><DeleteOutlined fontSize="small" /></IconButton>
    </Stack>
  );
}

function Stages({ stages, problem, onChange }: { stages: StageDraft[]; problem: Problem; onChange: SetList<StageDraft> }) {
  const { set, add, move: moveStage, remove } = actions(stages, onChange);
  const missing = (Object.keys(STAGES) as StageKind[]).filter((kind) => !stages.some((stage) => stage.kind === kind));
  const hasPrice = stages.some((stage) => stage.criteria.some((criterion) => criterion.is_price));
  return (
    <Section title="Этапы">
      <Typography variant="body2" color="textSecondary">Идут в этом порядке. Веса критериев всех этапов вместе дают 100.</Typography>
      {stages.map((stage, index) => {
        const path = `settings.stages.${index}`;
        const name = STAGES[stage.kind];
        return (
          <Paper key={stage.kind} variant="outlined" sx={{ p: 2 }}>
            <Stack spacing={2}>
              <Stack direction="row" spacing={2} sx={{ alignItems: 'center', justifyContent: 'space-between' }}>
                <Typography variant="subtitle1" component="h3">{index + 1}. {name}</Typography>
                <RowButtons name={name} index={index} count={stages.length} onMove={moveStage} onRemove={remove} />
              </Stack>
              <ProblemText text={problem(`${path}.kind`)} />
              <TextField
                size="small" label="Срок приёма, дней" value={stage.days} sx={{ maxWidth: 260 }}
                onChange={(e) => set(index, { days: e.target.value })}
                {...hint(problem(`${path}.days`))}
              />
              {isScored(stage.kind) && (
                <Criteria stage={stage} hasPrice={hasPrice} path={`${path}.criteria`} problem={problem} onChange={(criteria, reordered) => replace(index, { criteria }, reordered)} />
              )}
              {stage.kind === 'rebid'
                ? <Typography variant="body2">Поставщик подаёт только новую цену, не выше прежней.</Typography>
                : <Documents stage={stage} path={`${path}.documents`} problem={problem} onChange={(documents, reordered) => replace(index, { documents }, reordered)} />}
            </Stack>
          </Paper>
        );
      })}
      <ProblemText text={problem('settings.stages')} />
      <Stack direction="row" sx={{ flexWrap: 'wrap', gap: 1 }}>
        {missing.map((kind) => <Button key={kind} size="small" variant="outlined" onClick={() => add(newStage(kind))}>+ {STAGES[kind]}</Button>)}
      </Stack>
    </Section>
  );

  function replace(index: number, change: Partial<StageDraft>, reordered: boolean) {
    onChange(stages.map((stage, i) => (i === index ? { ...stage, ...change } : stage)), reordered);
  }
}

type PartProps<K extends 'criteria' | 'documents'> = { stage: StageDraft; path: string; problem: Problem; onChange: SetList<StageDraft[K][number]> };

function Criteria({ stage, hasPrice, path, problem, onChange }: PartProps<'criteria'> & { hasPrice: boolean }) {
  const { set, add, move: moveRow, remove } = actions(stage.criteria, onChange);
  return (
    <Stack spacing={1}>
      <Typography variant="subtitle2">Критерии оценки</Typography>
      <ProblemText text={problem(path)} />
      {stage.criteria.map((criterion, index) => (
        <Box key={criterion.id}>
          <Stack direction={{ xs: 'column', sm: 'row' }} spacing={1} sx={{ alignItems: 'flex-start' }}>
            <TextField size="small" fullWidth label="Критерий" value={criterion.title} onChange={(e) => set(index, { title: e.target.value })} {...hint(problem(`${path}.${index}.title`))} />
            <TextField
              size="small" label="Вес" value={criterion.weight} sx={{ width: 110, flexShrink: 0 }}
              onChange={(e) => set(index, { weight: e.target.value })} {...hint(problem(`${path}.${index}.weight`))}
              slotProps={{ htmlInput: { inputMode: 'numeric' } }}
            />
            {stage.kind === 'commercial' && (
              <FormControlLabel
                label="Цена" title="Балл считается по формуле, эксперты его не ставят"
                control={<Switch checked={criterion.is_price} disabled={hasPrice && !criterion.is_price} onChange={(e) => set(index, { is_price: e.target.checked })} />}
              />
            )}
            <RowButtons name={criterion.title || 'критерий'} index={index} count={stage.criteria.length} onMove={moveRow} onRemove={remove} />
          </Stack>
          <ProblemText text={problem(`${path}.${index}.is_price`)} />
        </Box>
      ))}
      <Box><Button size="small" onClick={() => add(newCriterion())}>+ Критерий</Button></Box>
    </Stack>
  );
}

function Documents({ stage, path, problem, onChange }: PartProps<'documents'>) {
  const { set, add, move: moveRow, remove } = actions(stage.documents, onChange);
  return (
    <Stack spacing={1}>
      <Typography variant="subtitle2">Документы поставщика</Typography>
      <ProblemText text={problem(path)} />
      {stage.documents.map((document, index) => (
        <Stack key={document.id} direction={{ xs: 'column', sm: 'row' }} spacing={1} sx={{ alignItems: 'flex-start' }}>
          <TextField size="small" fullWidth label="Документ" value={document.title} onChange={(e) => set(index, { title: e.target.value })} {...hint(problem(`${path}.${index}.title`))} />
          <FormControlLabel label="Обязателен" control={<Switch checked={document.required} onChange={(e) => set(index, { required: e.target.checked })} />} />
          <RowButtons name={document.title || 'документ'} index={index} count={stage.documents.length} onMove={moveRow} onRemove={remove} />
        </Stack>
      ))}
      <Box><Button size="small" onClick={() => add(newDocument())}>+ Документ</Button></Box>
    </Stack>
  );
}

const MANAGER = 'manager';

function Fields({ fields, stages, problem, onChange }: { fields: FieldDraft[]; stages: StageDraft[]; problem: Problem; onChange: SetList<FieldDraft> }) {
  const { set, add, move: moveField, remove } = actions(fields, onChange);
  const available: StageKind[] = stages.map((stage) => stage.kind).filter((kind) => kind !== 'rebid');
  return (
    <Section title="Дополнительные поля">
      <Typography variant="body2" color="textSecondary">Сведения, которые нужны только в тендерах этого типа. Порядок здесь и есть порядок на экране.</Typography>
      {fields.map((field, index) => {
        const path = `settings.fields.${index}`;
        const isMissing = field.stage !== null && !available.includes(field.stage);
        return (
          <Paper key={field.key} variant="outlined" sx={{ p: 2 }}>
            <Stack spacing={2}>
              <Stack direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
                <TextField size="small" fullWidth required label="Название поля" value={field.title} onChange={(e) => set(index, { title: e.target.value })} {...hint(problem(`${path}.title`))} />
                <RowButtons name={field.title || 'поле'} index={index} count={fields.length} onMove={moveField} onRemove={remove} />
              </Stack>
              <ProblemText text={problem(`${path}.key`)} />
              <Box sx={{ display: 'grid', gap: 2, gridTemplateColumns: { xs: '1fr', sm: 'repeat(3, 1fr)' } }}>
                <TextField select size="small" label="Вид" value={field.kind} onChange={(e) => set(index, withKind(field, e.target.value as FieldKind))}>
                  {Object.entries(KINDS).map(([kind, title]) => <MenuItem key={kind} value={kind}>{title}</MenuItem>)}
                </TextField>
                <TextField
                  select size="small" label="Кто заполняет" value={field.stage ?? MANAGER}
                  onChange={(e) => set(index, withStage(field, e.target.value === MANAGER ? null : e.target.value as StageKind))}
                  {...hint(problem(`${path}.stage`))}
                >
                  <MenuItem value={MANAGER}>Менеджер в карточке тендера</MenuItem>
                  {available.map((kind) => <MenuItem key={kind} value={kind}>Поставщик: {STAGES[kind].toLowerCase()}</MenuItem>)}
                  {isMissing && <MenuItem value={field.stage!}>{STAGES[field.stage!]}: этап удалён</MenuItem>}
                </TextField>
                <TextField
                  select size="small" label="Кто видит" value={field.visible_to} disabled={field.stage !== null}
                  onChange={(e) => set(index, { visible_to: e.target.value as VisibleTo })}
                  {...hint(problem(`${path}.visible_to`), field.stage ? 'И сам поставщик' : undefined)}
                >
                  {Object.entries(VISIBILITY).map(([code, title]) => <MenuItem key={code} value={code}>{title}</MenuItem>)}
                </TextField>
              </Box>
              {field.kind === 'choice' && <Options field={field} path={`${path}.options`} problem={problem} onChange={(options, reordered) => onChange(fields.map((item, i) => (i === index ? { ...item, options } : item)), reordered)} />}
              <FormControlLabel label="Обязательное" control={<Switch checked={field.required} onChange={(e) => set(index, { required: e.target.checked })} />} />
            </Stack>
          </Paper>
        );
      })}
      {fields.length > 0 && <Divider />}
      <Box><Button size="small" variant="outlined" onClick={() => add(newField(fields))}>+ Поле</Button></Box>
    </Section>
  );
}

function Options({ field, path, problem, onChange }: { field: FieldDraft; path: string; problem: Problem; onChange: SetList<FieldDraft['options'][number]> }) {
  const { set, add, move: moveRow, remove } = actions(field.options, onChange);
  return (
    <Stack spacing={1}>
      <Typography variant="subtitle2">Варианты</Typography>
      {field.options.map((option, index) => (
        <Stack key={option.id} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <TextField size="small" fullWidth label={`Вариант ${index + 1}`} value={option.text} onChange={(e) => set(index, { text: e.target.value })} {...hint(problem(`${path}.${index}`))} />
          <RowButtons name={option.text || 'вариант'} index={index} count={field.options.length} onMove={moveRow} onRemove={remove} />
        </Stack>
      ))}
      <ProblemText text={problem(path)} />
      <Box><Button size="small" onClick={() => add(newItem())}>+ Вариант</Button></Box>
    </Stack>
  );
}

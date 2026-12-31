import { useState } from 'react';
import { Button, Dialog, DialogActions, DialogContent, DialogTitle, MenuItem, Stack, TextField, Typography } from '@mui/material';
import { TenderFields } from './TenderFields';
import { STAGES } from './tenderType';
import type { Settings, StageKind } from './tenderType';

const MANAGER = 'manager';

/** Как форма выглядит для менеджера и поставщика. Заполнить можно для пробы, ничего не отправляется. */
export function TenderTypePreview({ settings, onClose }: { settings: Settings; onClose: () => void }) {
  const [view, setView] = useState<StageKind | typeof MANAGER>(MANAGER);
  const [values, setValues] = useState<Record<string, string>>({});
  const stage = settings.stages.find((item) => item.kind === view);
  const fields = settings.fields.filter((field) => field.stage === (stage?.kind ?? null));

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <DialogTitle>Предпросмотр</DialogTitle>
      <DialogContent>
        <Stack spacing={2} sx={{ pt: 1 }}>
          <TextField select label="Чьими глазами" value={view} onChange={(e) => setView(e.target.value as typeof view)}>
            <MenuItem value={MANAGER}>Менеджер: карточка тендера</MenuItem>
            {settings.stages.map(({ kind }) => <MenuItem key={kind} value={kind}>Поставщик: {STAGES[kind].toLowerCase()}</MenuItem>)}
          </TextField>
          <Typography variant="body2" color="text.secondary">
            Поля можно заполнить для пробы, данные никуда не отправляются. Общие для всех тендеров сведения и цены по позициям здесь не показаны.
          </Typography>
          <TenderFields fields={fields} values={values} onChange={(key, value) => setValues((current) => ({ ...current, [key]: value }))} />
          {stage?.kind === 'rebid' && <Typography>Поставщик указывает только новую цену.</Typography>}
          {fields.length === 0 && stage?.kind !== 'rebid' && <Typography>Дополнительных полей нет.</Typography>}
          {stage && <Typography>Срок приёма, дней: {stage.days}</Typography>}
          {stage && stage.documents.length > 0 && (
            <List title="Приложить документы" lines={stage.documents.map(({ title, required }) => `${title || 'Без названия'}${required ? ' (обязательно)' : ''}`)} />
          )}
          {stage && stage.criteria.length > 0 && (
            <List title="Как оценивают" lines={stage.criteria.map(({ title, weight }) => `${title || 'Без названия'}: ${weight} из 100`)} />
          )}
        </Stack>
      </DialogContent>
      <DialogActions><Button onClick={onClose}>Закрыть</Button></DialogActions>
    </Dialog>
  );
}

function List({ title, lines }: { title: string; lines: string[] }) {
  return (
    <div>
      <Typography variant="subtitle2">{title}</Typography>
      <ul>{lines.map((line, index) => <li key={index}>{line}</li>)}</ul>
    </div>
  );
}

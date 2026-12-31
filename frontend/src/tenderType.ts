/** Тип тендера: форма ответа сервера, подписи и черновик редактора. */

export type StageKind = 'qualification' | 'technical' | 'commercial' | 'rebid';
export type FieldKind = 'string' | 'text' | 'integer' | 'amount' | 'date' | 'boolean' | 'choice';
export type VisibleTo = 'everyone' | 'participants' | 'staff';

export type FieldSpec = {
  key: string;
  title: string;
  kind: FieldKind;
  required: boolean;
  /** Этап, на котором заполняет поставщик. `null`: заполняет менеджер. */
  stage: StageKind | null;
  visible_to: VisibleTo;
  options: string[];
};
export type Criterion = { title: string; weight: number; is_price: boolean };
export type DocumentSpec = { title: string; required: boolean };
export type StageSpec = { kind: StageKind; days: number; criteria: Criterion[]; documents: DocumentSpec[] };
export type Settings = { description: string; fields: FieldSpec[]; stages: StageSpec[] };
export type TenderType = { id: number; title: string; is_active: boolean; version: number; settings: Settings };

/** Списки ниже тест сверяет с docs/openapi.json. */
export const STAGES: Record<StageKind, string> = {
  qualification: 'Квалификация',
  technical: 'Техническое предложение',
  commercial: 'Коммерческое предложение',
  rebid: 'Переторжка',
};

export const KINDS: Record<FieldKind, string> = {
  string: 'Строка',
  text: 'Текст',
  integer: 'Целое число',
  amount: 'Сумма в тенге',
  date: 'Дата',
  boolean: 'Да или нет',
  choice: 'Выбор из списка',
};

export const VISIBILITY: Record<VisibleTo, string> = {
  everyone: 'Все, включая гостя',
  participants: 'Участники и сотрудники',
  staff: 'Только сотрудники',
};

/** Баллы ставят только на этих этапах. */
export const isScored = (kind: StageKind) => kind === 'technical' || kind === 'commercial';

// Черновик. Числа хранятся текстом, пока их набирают, а `id` нужен, чтобы строки не путались при перестановке.
export type Item = { id: number; text: string };
export type CriterionDraft = { id: number; title: string; weight: string; is_price: boolean };
export type DocumentDraft = { id: number; title: string; required: boolean };
export type FieldDraft = Omit<FieldSpec, 'options'> & { options: Item[] };
export type StageDraft = { kind: StageKind; days: string; criteria: CriterionDraft[]; documents: DocumentDraft[] };
export type Draft = { title: string; is_active: boolean; description: string; fields: FieldDraft[]; stages: StageDraft[] };

let lastId = 0;
export const newId = () => ++lastId;

export const newItem = (text = ''): Item => ({ id: newId(), text });
export const newCriterion = (): CriterionDraft => ({ id: newId(), title: '', weight: '', is_price: false });
export const newDocument = (): DocumentDraft => ({ id: newId(), title: '', required: true });
export const newStage = (kind: StageKind): StageDraft => ({ kind, days: '7', criteria: [], documents: [] });

/** Имя, под которым хранится значение, администратору не показываем. */
export function newField(fields: FieldDraft[]): FieldDraft {
  const numbers = fields.map(({ key }) => Number(/^field_(\d+)$/.exec(key)?.[1] ?? 0));
  const key = `field_${Math.max(0, ...numbers) + 1}`;
  return { key, title: '', kind: 'string', required: false, stage: null, visible_to: 'everyone', options: [] };
}

/** Новый тип сразу можно сохранить: один этап, всё решает цена. */
export function toDraft(type: TenderType | null): Draft {
  if (!type) {
    const price = { ...newCriterion(), title: 'Цена', weight: '100', is_price: true };
    return { title: '', is_active: true, description: '', fields: [], stages: [{ ...newStage('commercial'), criteria: [price] }] };
  }
  const { title, is_active, settings } = type;
  return {
    title,
    is_active,
    description: settings.description,
    fields: settings.fields.map((field) => ({ ...field, options: field.options.map(newItem) })),
    stages: settings.stages.map((stage) => ({
      kind: stage.kind,
      days: String(stage.days),
      criteria: stage.criteria.map((criterion) => ({ ...criterion, id: newId(), weight: String(criterion.weight) })),
      documents: stage.documents.map((document) => ({ ...document, id: newId() })),
    })),
  };
}

/** Пустое и неверное число становится нулём: сервер ответит, какие границы допустимы. */
export function wholeNumber(text: string): number {
  return /^\d{1,6}$/.test(text.trim()) ? Number(text) : 0;
}

export function toSettings(draft: Draft): Settings {
  return {
    description: draft.description,
    fields: draft.fields.map((field) => ({ ...field, options: field.options.map(({ text }) => text) })),
    stages: draft.stages.map((stage) => ({
      kind: stage.kind,
      days: wholeNumber(stage.days),
      criteria: stage.criteria.map(({ title, weight, is_price }) => ({ title, weight: wholeNumber(weight), is_price })),
      documents: stage.documents.map(({ title, required }) => ({ title, required })),
    })),
  };
}

export function weightTotal(stages: StageDraft[]): number {
  return stages.flatMap((stage) => stage.criteria).reduce((sum, { weight }) => sum + wholeNumber(weight), 0);
}

export function weightText(total: number): string {
  if (total === 100) return 'Сумма весов: 100 из 100';
  return `Сумма весов: ${total} из 100, ${total < 100 ? `осталось ${100 - total}` : `лишних ${total - 100}`}`;
}

/** У выбора из списка нужны варианты, у остальных видов их быть не должно. */
export function withKind(field: FieldDraft, kind: FieldKind): FieldDraft {
  if (kind !== 'choice') return { ...field, kind, options: [] };
  return { ...field, kind, options: field.options.length ? field.options : [newItem(), newItem()] };
}

/** Поле поставщика видят только сотрудники: предложения закрыты от других участников. */
export function withStage(field: FieldDraft, stage: StageKind | null): FieldDraft {
  return { ...field, stage, visible_to: stage ? 'staff' : field.visible_to };
}

export function move<T>(list: T[], index: number, step: -1 | 1): T[] {
  const next = [...list];
  const [item] = next.splice(index, 1);
  next.splice(index + step, 0, item);
  return next;
}

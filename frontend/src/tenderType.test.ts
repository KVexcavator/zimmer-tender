import { expect, it } from 'vitest';
import { KINDS, STAGES, VISIBILITY, move, newField, toDraft, toSettings, weightText, weightTotal, wholeNumber, withKind, withStage } from './tenderType';
import type { TenderType } from './tenderType';

type Name = 'StageKind' | 'FieldKind' | 'VisibleTo';
type Schema = { components: { schemas: Record<Name, { enum?: string[]; oneOf?: { enum: string[] }[] }> } };

const files = import.meta.glob<Schema>('../../docs/openapi.json', { eager: true, import: 'default' });
const { schemas } = Object.values(files)[0].components;
const codes = (name: Name) => [...(schemas[name].enum ?? schemas[name].oneOf!.flatMap((item) => item.enum))].sort();

const TYPE: TenderType = {
  id: 1, title: 'Товары', is_active: true, version: 3,
  settings: {
    description: 'Поставка',
    fields: [
      { key: 'field_2', title: 'Город', kind: 'string', required: true, stage: null, visible_to: 'everyone', options: [] },
      { key: 'terms', title: 'Условия', kind: 'choice', required: false, stage: 'technical', visible_to: 'staff', options: ['Опт', 'Розница'] },
    ],
    stages: [
      { kind: 'technical', days: 5, criteria: [{ title: 'Опыт', weight: 40, is_price: false }], documents: [{ title: 'Лицензия', required: true }] },
      { kind: 'commercial', days: 7, criteria: [{ title: 'Цена', weight: 60, is_price: true }], documents: [] },
    ],
  },
};

it('подписи есть у всех кодов сервера, лишних нет', () => {
  expect(Object.keys(STAGES).sort()).toEqual(codes('StageKind'));
  expect(Object.keys(KINDS).sort()).toEqual(codes('FieldKind'));
  expect(Object.keys(VISIBILITY).sort()).toEqual(codes('VisibleTo'));
});

it('открыть и сохранить без правок ничего не меняет', () => {
  expect(toSettings(toDraft(TYPE))).toEqual(TYPE.settings);
});

it('новый тип сразу верен: один этап, цена 100', () => {
  const draft = toDraft(null);
  expect(weightTotal(draft.stages)).toBe(100);
  expect(toSettings(draft).stages).toEqual([{ kind: 'commercial', days: 7, criteria: [{ title: 'Цена', weight: 100, is_price: true }], documents: [] }]);
});

it('недописанное число не ломает запрос', () => {
  for (const text of ['', ' ', '1.5', '-3', 'семь', '99999999999']) expect(wholeNumber(text), text).toBe(0);
  expect(wholeNumber(' 30 ')).toBe(30);
});

it('сумма весов считается по всем этапам', () => {
  expect(weightTotal(toDraft(TYPE).stages)).toBe(100);
  expect(weightText(100)).toBe('Сумма весов: 100 из 100');
  expect(weightText(80)).toBe('Сумма весов: 80 из 100, осталось 20');
  expect(weightText(130)).toBe('Сумма весов: 130 из 100, лишних 30');
});

it('имена новых полей не повторяются', () => {
  const { fields } = toDraft(TYPE);
  const first = newField(fields);
  expect(first.key).toBe('field_3');
  expect(newField([...fields, first]).key).toBe('field_4');
  expect(newField([]).key).toBe('field_1');
});

it('вид и этап приводят остальные свойства в порядок', () => {
  const field = newField([]);
  const choice = withKind(field, 'choice');
  expect(choice.options).toHaveLength(2);
  expect(withKind(choice, 'date').options).toEqual([]);
  expect(withStage(field, 'technical').visible_to).toBe('staff');
  expect(withStage(field, null).visible_to).toBe('everyone');
});

it('перестановка меняет соседей местами', () => {
  expect(move(['а', 'б', 'в'], 2, -1)).toEqual(['а', 'в', 'б']);
  expect(move(['а', 'б', 'в'], 0, 1)).toEqual(['б', 'а', 'в']);
});

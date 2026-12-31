import { expect, it } from 'vitest';
import { ACTIONS, NO_FILTER, OBJECTS, auditPath, detailLines, objectText } from './audit';
import type { AuditEvent } from './audit';
import { formatTime } from './time';

type Schema = { components: { schemas: Record<'AuditAction' | 'AuditObject', { enum?: string[]; oneOf?: { enum: string[] }[] }> } };

const files = import.meta.glob<Schema>('../../docs/openapi.json', { eager: true, import: 'default' });
const { schemas } = Object.values(files)[0].components;
const codes = (name: 'AuditAction' | 'AuditObject') => schemas[name].enum ?? schemas[name].oneOf!.flatMap((item) => item.enum);

it('у каждого события и объекта есть название, лишних нет', () => {
  expect(Object.keys(ACTIONS).sort()).toEqual([...codes('AuditAction')].sort());
  expect(Object.keys(OBJECTS).sort()).toEqual([...codes('AuditObject')].sort());
});

it('подробности показывают словами только то, что изменилось', () => {
  expect(detailLines({
    email: { from: 'a@b.kz', to: 'a@b.kz' },
    role: { from: 'manager', to: 'expert' },
    is_active: { from: true, to: false },
    decision_note: 'как есть',
  })).toEqual(['Роль: Менеджер закупок → Эксперт комиссии', 'Активен: да → нет', 'decision_note: как есть']);
  expect(detailLines({ status: { from: 'pending', to: 'accredited' }, reason: 'Документы в порядке' }))
    .toEqual(['Статус: На проверке → Аккредитован', 'Причина: Документы в порядке']);
  expect(detailLines({ min_days: { from: 7, to: 10 }, max_file_mb: { from: 20, to: 20 } })).toEqual(['Минимальный срок приёма, дней: 7 → 10']);
  expect(detailLines({})).toEqual([]);
});

it('объект понятен без знания кодов', () => {
  const event = (object_type: string, object_id: string | null, object_name: string | null = null) => objectText({ object_type, object_id, object_name } as AuditEvent);
  expect(event('supplier', '4', 'ТОО Дельта')).toBe('Поставщик №4, ТОО Дельта');
  expect(event('supplier', '4')).toBe('Поставщик №4');
  expect(event('http', '/api/admin/users')).toBe('/api/admin/users');
  expect(event('auth', null)).toBe('—');
});

it('в запрос попадают только заполненные фильтры', () => {
  expect(auditPath(NO_FILTER)).toBe('/api/admin/audit');
  expect(auditPath({ ...NO_FILTER, actor: 3, objectType: 'user', objectId: ' 7 ', from: '2026-03-01', to: '0020-03-01', refreshes: true }))
    .toBe('/api/admin/audit?actor=3&object_type=user&object_id=7&from=2026-03-01&refreshes=true');
  expect(auditPath({ ...NO_FILTER, objectType: 'auth', objectId: '7' })).toBe('/api/admin/audit?object_type=auth');
});

it('время показано по Казахстану', () => {
  expect(formatTime('2026-03-10T19:00:05+00:00')).toBe('11.03.2026, 00:00:05');
});

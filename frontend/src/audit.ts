import { ROLE_LABELS } from './access';
import { SETTINGS, SETTING_NAMES } from './settings';
import { STATUSES } from './supplier';
import { setPeriod } from './time';

export type AuditEvent = {
  id: number;
  at: string;
  actor_id: number | null;
  actor_name: string | null;
  actor_email: string | null;
  action: string;
  object_type: string;
  object_id: string | null;
  object_name: string | null;
  ip: string | null;
  details: Record<string, unknown>;
};

/** Названия событий. Тест сверяет их с кодами сервера из docs/openapi.json. */
export const ACTIONS: Record<string, string> = {
  'auth.register': 'Регистрация поставщика',
  'auth.login': 'Вход',
  'auth.login_failed': 'Неудачный вход',
  'auth.logout': 'Выход',
  'auth.refresh': 'Продление сессии',
  'auth.refresh_reuse': 'Повтор старого токена, возможна кража',
  'auth.password_change': 'Смена своего пароля',
  'auth.password_reset': 'Сброс пароля администратором',
  'access.denied': 'Отказ в доступе',
  'user.create': 'Создание сотрудника',
  'user.update': 'Изменение пользователя',
  'supplier.update': 'Изменение профиля поставщика',
  'supplier.decision': 'Решение по аккредитации',
  'tender_type.create': 'Создание типа тендера',
  'tender_type.update': 'Изменение типа тендера',
  'category.create': 'Создание категории',
  'category.update': 'Изменение категории',
  'settings.update': 'Изменение настроек площадки',
};

export const OBJECTS: Record<string, string> = {
  auth: 'Вход и пароль',
  refresh_token: 'Сессия',
  http: 'Адрес',
  user: 'Пользователь',
  supplier: 'Поставщик',
  tender_type: 'Тип тендера',
  category: 'Категория',
  settings: 'Настройки площадки',
};

/** Объекты, у которых есть номер. */
export const NUMBERED = ['user', 'supplier', 'tender_type', 'category'];

export function objectText({ object_type, object_id, object_name }: AuditEvent): string {
  if (object_id === null) return '—';
  if (!NUMBERED.includes(object_type)) return object_id;
  const title = `${OBJECTS[object_type]} №${object_id}`;
  return object_name ? `${title}, ${object_name}` : title;
}

const DETAILS: Record<string, string> = {
  email: 'Email',
  full_name: 'Имя',
  role: 'Роль',
  is_active: 'Активен',
  status: 'Статус',
  supplier: 'Статус',
  reason: 'Причина',
  title: 'Название',
  version: 'Версия',
  settings_changed: 'Настройка изменена',
  company_changed: 'Название или БИН изменены',
  method: 'Метод',
  actual_role: 'Роль',
  ...Object.fromEntries(SETTING_NAMES.map((name) => [name, SETTINGS[name].title])),
};

function valueText(value: unknown): string {
  if (value === null || value === undefined || value === '') return 'пусто';
  if (typeof value === 'boolean') return value ? 'да' : 'нет';
  if (typeof value !== 'string') return JSON.stringify(value);
  const names: Record<string, string> = ROLE_LABELS;
  if (Object.hasOwn(names, value)) return names[value];
  return Object.hasOwn(STATUSES, value) ? STATUSES[value as keyof typeof STATUSES].label : value;
}

/** Подробности словами. У изменений видны только те поля, которые поменялись. */
export function detailLines(details: Record<string, unknown>): string[] {
  return Object.entries(details).flatMap(([key, value]) => {
    const label = Object.hasOwn(DETAILS, key) ? DETAILS[key] : key;
    if (typeof value === 'object' && value !== null && 'from' in value && 'to' in value) {
      return value.from === value.to ? [] : [`${label}: ${valueText(value.from)} → ${valueText(value.to)}`];
    }
    return [`${label}: ${valueText(value)}`];
  });
}

export type AuditFilter = {
  actor: number | null;
  action: string;
  objectType: string;
  objectId: string;
  from: string;
  to: string;
  refreshes: boolean;
};

export const NO_FILTER: AuditFilter = { actor: null, action: '', objectType: '', objectId: '', from: '', to: '', refreshes: false };

export function auditPath(filter: AuditFilter): string {
  const query = new URLSearchParams();
  if (filter.actor !== null) query.set('actor', String(filter.actor));
  if (filter.action) query.set('action', filter.action);
  if (filter.objectType) query.set('object_type', filter.objectType);
  if (NUMBERED.includes(filter.objectType) && filter.objectId.trim()) query.set('object_id', filter.objectId.trim());
  setPeriod(query, filter);
  if (filter.refreshes) query.set('refreshes', 'true');
  return query.size ? `/api/admin/audit?${query}` : '/api/admin/audit';
}

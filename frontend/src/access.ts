import { matchPath } from 'react-router-dom';
import type { Me } from './api';

export type Role = Me['role'];

export const ROLE_LABELS: Record<Role, string> = {
  admin: 'Администратор',
  manager: 'Менеджер закупок',
  expert: 'Эксперт комиссии',
  approver: 'Руководитель',
  supplier: 'Поставщик',
};

const EVERYONE: Role[] = ['admin', 'manager', 'expert', 'approver', 'supplier'];

/**
 * Единственный список защищённых страниц: из него строятся и меню, и проверка доступа.
 * `menu`: пункт меню, страница вне меню или название раздела меню.
 */
export const PAGES = [
  { path: '/', title: 'Главная', roles: EVERYONE, menu: true },
  { path: '/profile', title: 'Мой профиль', roles: ['supplier'], menu: true },
  { path: '/suppliers', title: 'Поставщики', roles: ['manager', 'admin'], menu: true },
  { path: '/suppliers/:id', title: 'Карточка поставщика', roles: ['manager', 'admin'], menu: false },
  { path: '/users', title: 'Пользователи', roles: ['admin'], menu: true },
  { path: '/tender-types', title: 'Типы тендеров', roles: ['admin'], menu: 'Настройка' },
  { path: '/tender-types/:id', title: 'Тип тендера', roles: ['admin'], menu: false },
  { path: '/categories', title: 'Категории закупок', roles: ['admin'], menu: 'Настройка' },
  { path: '/settings', title: 'Настройки площадки', roles: ['admin'], menu: 'Настройка' },
  { path: '/audit', title: 'Журнал', roles: ['admin'], menu: 'Система' },
  { path: '/errors', title: 'Сбои', roles: ['admin'], menu: 'Система' },
  { path: '/status', title: 'Состояние', roles: ['admin'], menu: 'Система' },
  { path: '/password', title: 'Смена пароля', roles: EVERYONE, menu: false },
] as const satisfies readonly { path: string; title: string; roles: readonly Role[]; menu: boolean | string }[];

export type PagePath = (typeof PAGES)[number]['path'];
export type Access = 'ok' | 'login' | 'password' | 'forbidden';

/** Страница не из списка считается запрещённой. */
export function access(me: Me | null, path: string): Access {
  if (!me) return 'login';
  if (me.must_change_password) return path === '/password' ? 'ok' : 'password';
  const roles: readonly Role[] = PAGES.find((page) => matchPath(page.path, path))?.roles ?? [];
  return roles.includes(me.role) ? 'ok' : 'forbidden';
}

/** Страницы, у которых есть пункт меню. */
export type MenuPath = Exclude<(typeof PAGES)[number], { menu: false }>['path'];

/** Зачем нужна страница: строка под её заголовком и на карточке главной. */
export const HINTS: Record<MenuPath, string> = {
  '/': '',
  '/profile': 'Сведения о компании, по которым её допускают к тендерам',
  '/suppliers': 'Компании, которые зарегистрировались, и их аккредитация',
  '/users': 'Сотрудники и поставщики, их роли и доступ',
  '/tender-types': 'Этапы, критерии, документы и поля для каждого вида закупки',
  '/categories': 'Список, из которого менеджер выбирает категорию тендера',
  '/settings': 'Общие правила для всех тендеров',
  '/audit': 'Кто, что и когда сделал на площадке',
  '/errors': 'Что сломалось, у кого и по какой причине',
  '/status': 'Работают ли база, хранилище и другие части площадки',
};

export type MenuItem = { path: MenuPath; title: string };
export type MenuEntry = (MenuItem & { pages?: undefined }) | { title: string; pages: MenuItem[] };

/** Меню роли: отдельные страницы и разделы. Раздел стоит на месте своей первой страницы. */
export function menuFor(me: Me | null): MenuEntry[] {
  const entries: MenuEntry[] = [];
  for (const { path, title, menu } of PAGES) {
    if (!menu || access(me, path) !== 'ok') continue;
    if (menu === true) {
      entries.push({ path, title });
      continue;
    }
    const group = entries.find((entry) => entry.pages && entry.title === menu);
    if (group?.pages) group.pages.push({ path, title });
    else entries.push({ title: menu, pages: [{ path, title }] });
  }
  return entries;
}

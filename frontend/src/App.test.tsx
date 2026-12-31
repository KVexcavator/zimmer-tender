import { renderToString } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import App from './App';
import { PAGES, access, menuFor } from './access';
import type { Access, Role } from './access';
import type { Me } from './api';
import { clientError } from './errors/appError';
import { SessionContext } from './session';
import type { Session } from './session';
import { DECISIONS } from './supplier';

function user(role: Role, mustChange = false): Me {
  return { id: 1, email: 'a@example.kz', full_name: 'Тест', role, must_change_password: mustChange };
}

const SESSION: Session = {
  me: null, loading: false, startError: null, loggedOut: false,
  connect: async () => {}, reload: async () => null, logout: async () => ({ ok: true, status: 200, body: null }),
};

function render(me: Me | null, path: string) {
  const session = { ...SESSION, me };
  return renderToString(
    <SessionContext value={session}>
      <MemoryRouter initialEntries={[path]}><App /></MemoryRouter>
    </SessionContext>,
  );
}

const ROLES: Role[] = ['admin', 'manager', 'expert', 'approver', 'supplier'];

// Ожидания записаны отдельно от PAGES, чтобы случайная правка таблицы уронила тест.
const EXPECTED: Record<string, Role[]> = {
  '/': ROLES,
  '/password': ROLES,
  '/profile': ['supplier'],
  '/suppliers': ['admin', 'manager'],
  '/suppliers/:id': ['admin', 'manager'],
  '/users': ['admin'],
  '/tender-types': ['admin'],
  '/tender-types/:id': ['admin'],
  '/categories': ['admin'],
  '/settings': ['admin'],
  '/audit': ['admin'],
  '/errors': ['admin'],
  '/status': ['admin'],
};

describe('доступ к страницам', () => {
  it('таблица покрывает все страницы', () => {
    expect(PAGES.map((page) => page.path).sort()).toEqual(Object.keys(EXPECTED).sort());
  });

  for (const role of ROLES) {
    it(`роль ${role}`, () => {
      for (const [path, allowed] of Object.entries(EXPECTED)) {
        const expected: Access = allowed.includes(role) ? 'ok' : 'forbidden';
        expect(access(user(role), path), path).toBe(expected);
        expect(render(user(role), path).includes('Нет доступа'), path).toBe(expected === 'forbidden');
      }
    });

    it(`временный пароль, роль ${role}`, () => {
      const me = user(role, true);
      for (const path of Object.keys(EXPECTED)) {
        expect(access(me, path), path).toBe(path === '/password' ? 'ok' : 'password');
      }
      expect(menuFor(me)).toEqual([]);
      expect(render(me, '/password')).toContain('Временный пароль');
      expect(render(me, '/')).not.toContain('Добро пожаловать');
    });
  }

  it('гость попадает на вход и ничего не видит', () => {
    for (const path of Object.keys(EXPECTED)) expect(access(null, path), path).toBe('login');
    expect(render(null, '/users')).not.toContain('Пользователи');
    expect(render(null, '/login')).toContain('Регистрация поставщика');
  });

  it('карточка поставщика по настоящему адресу', () => {
    expect(access(user('manager'), '/suppliers/7')).toBe('ok');
    expect(access(user('supplier'), '/suppliers/7')).toBe('forbidden');
    expect(render(user('expert'), '/suppliers/7')).toContain('Нет доступа');
  });

  it('неизвестный адрес', () => {
    expect(access(user('admin'), '/unknown')).toBe('forbidden');
    expect(render(user('admin'), '/unknown')).toContain('Страница не найдена');
  });
});

describe('меню', () => {
  it.each([
    ['admin', ['Главная', 'Поставщики', 'Пользователи', 'Настройка: Типы тендеров, Категории закупок, Настройки площадки', 'Система: Журнал, Сбои, Состояние']],
    ['manager', ['Главная', 'Поставщики']],
    ['expert', ['Главная']],
    ['approver', ['Главная']],
    ['supplier', ['Главная', 'Мой профиль']],
  ] as [Role, string[]][])('%s', (role, titles) => {
    const shown = menuFor(user(role)).map(({ title, pages }) => (pages ? `${title}: ${pages.map((page) => page.title).join(', ')}` : title));
    expect(shown).toEqual(titles);
  });
});

it('решения менеджера совпадают с переходами сервера', () => {
  const pairs = Object.entries(DECISIONS).flatMap(([from, items]) => items.map((item) => `${from} -> ${item.status}`));
  expect(pairs.sort()).toEqual(['accredited -> blocked', 'blocked -> accredited', 'pending -> accredited', 'pending -> rejected']);
});

it('сервис недоступен при открытии: не страница входа, а сообщение с повтором', () => {
  const html = renderToString(
    <SessionContext value={{ ...SESSION, startError: clientError('NETWORK_ERROR') }}>
      <MemoryRouter><App /></MemoryRouter>
    </SessionContext>,
  );
  expect(html).toContain('Нет связи с сервисом');
  expect(html).toContain('Повторить');
  expect(html).not.toContain('Войти');
});

import { renderToString } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import App from './App';
import { PAGES, access, menuFor } from './access';
import type { Access, Role } from './access';
import { fieldErrors, fieldProps } from './api';
import type { Me } from './api';
import { SessionContext } from './session';
import { DECISIONS } from './supplier';

function user(role: Role, mustChange = false): Me {
  return { id: 1, email: 'a@example.kz', full_name: 'Тест', role, must_change_password: mustChange };
}

function render(me: Me | null, path: string) {
  const session = { me, loading: false, loggedOut: false, reload: async () => {}, logout: async () => {} };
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
    ['admin', ['Главная', 'Поставщики', 'Пользователи']],
    ['manager', ['Главная', 'Поставщики']],
    ['expert', ['Главная']],
    ['approver', ['Главная']],
    ['supplier', ['Главная', 'Мой профиль']],
  ] as [Role, string[]][])('%s', (role, titles) => {
    expect(menuFor(user(role)).map((page) => page.title)).toEqual(titles);
  });
});

describe('ошибки полей', () => {
  it('показываются у своего поля вместо подсказки', () => {
    const errors = fieldErrors({ body: { code: 'VALIDATION_ERROR', message: 'Нет', fields: { bin: 'БИН должен содержать 12 цифр' } } });
    expect(fieldProps(errors, 'bin', '12 цифр')).toEqual({ error: true, helperText: 'БИН должен содержать 12 цифр' });
    expect(fieldProps(errors, 'name', 'Как в уставе')).toEqual({ error: false, helperText: 'Как в уставе' });
  });

  it('ответ без полей или без тела не ломает форму', () => {
    expect(fieldErrors({ body: { code: 'CONFLICT', message: 'Нет' } })).toEqual({});
    expect(fieldErrors({ body: null })).toEqual({});
  });
});

it('решения менеджера совпадают с переходами сервера', () => {
  const pairs = Object.entries(DECISIONS).flatMap(([from, items]) => items.map((item) => `${from} -> ${item.status}`));
  expect(pairs.sort()).toEqual(['accredited -> blocked', 'blocked -> accredited', 'pending -> accredited', 'pending -> rejected']);
});

import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { Role } from '../access';
import { SessionContext } from '../session';
import { ErrorAlert } from './ErrorAlert';
import { PageBoundary, PageCrash } from './PageBoundary';
import { clientError, crashError, errorText, fieldText, serverError } from './appError';
import type { AppError } from './appError';
import { CLIENT_TEXTS, FIELD_TEXTS, NAMED_FIELD_TEXTS, SERVER_TEXTS } from './texts';

type Schema = { components: { schemas: Record<'ErrorCode' | 'FieldCode', { enum: string[] }> } };

// В образ Docker файл схемы не попадает, поэтому обычный import сломал бы там сборку.
const files = import.meta.glob<Schema>('../../../docs/openapi.json', { eager: true, import: 'default' });
const { schemas } = Object.values(files)[0].components;

describe('тексты', () => {
  it('у каждого кода сервера есть текст, лишних нет', () => {
    expect(Object.keys(SERVER_TEXTS).sort()).toEqual([...schemas.ErrorCode.enum].sort());
    expect(Object.keys(FIELD_TEXTS).sort()).toEqual([...schemas.FieldCode.enum].sort());
  });

  it('уточнения полей ссылаются на существующие коды', () => {
    for (const key of Object.keys(NAMED_FIELD_TEXTS)) expect(Object.keys(FIELD_TEXTS)).toContain(key.split('.')[1]);
  });

  it('все тексты на русском', () => {
    for (const text of Object.values({ ...SERVER_TEXTS, ...CLIENT_TEXTS, ...FIELD_TEXTS })) expect(text).toMatch(/^[А-ЯЁ]/);
  });
});

describe('ответ сервера', () => {
  const body = {
    code: 'VALIDATION_ERROR',
    fields: {
      bin: { code: 'BIN_FORMAT', params: { length: 12 } },
      name: { code: 'REQUIRED' },
      phone: { code: 'REQUIRED' },
      password: { code: 'TOO_SHORT', params: { min: 8 } },
      other: { code: 'NEW_CODE' },
    },
    request_id: '7f3a9c21',
  };

  it('ошибки полей становятся текстом с числами', () => {
    const error = serverError(400, body);
    expect(error.requestId).toBe('7f3a9c21');
    expect(fieldText(error, 'bin')).toBe('БИН должен содержать 12 цифр');
    expect(fieldText(error, 'password')).toBe('Не короче 8 символов');
    expect(fieldText(error, 'name')).toBe('Укажите название компании');
    expect(fieldText(error, 'phone')).toBe('Заполните это поле');
    expect(fieldText(error, 'other')).toBe('Неверное значение');
    expect(fieldText(error, 'address')).toBeUndefined();
    expect(fieldText(null, 'bin')).toBeUndefined();
  });

  it.each([
    [502, null, 'SERVICE_UNAVAILABLE'],
    [413, undefined, 'PAYLOAD_TOO_LARGE'],
    [500, 'текст', 'INTERNAL_ERROR'],
    [409, { code: 'FROM_THE_FUTURE' }, 'BAD_REQUEST'],
    [409, { code: 'toString', fields: ['x'] }, 'BAD_REQUEST'],
  ])('чужой ответ %s получает понятный код', (status, answer, code) => {
    const error = serverError(status, answer);
    expect(error).toMatchObject({ code, fields: {}, requestId: null });
    expect(errorText(error)).toBeTruthy();
  });
});

it('компонент показывает текст, а без ошибки ничего', () => {
  expect(renderToString(<ErrorAlert error={serverError(409, { code: 'BIN_TAKEN' })} />)).toContain('Этот БИН уже зарегистрирован');
  expect(renderToString(<ErrorAlert error={null} />)).toBe('');
});

function show(role: Role, node: ReactNode): string {
  const session = {
    me: { id: 1, email: 'a@example.kz', full_name: 'Тест', role, must_change_password: false },
    loading: false, startError: null, loggedOut: false,
    connect: async () => {}, reload: async () => null, logout: async () => ({ ok: true as const, status: 200, body: null }),
  };
  return renderToString(<SessionContext value={session}>{node}</SessionContext>);
}

const ID = '7f3a9c21';
const answer = (status: number, code: string) => serverError(status, { code, request_id: ID }, 'GET /api/suppliers');
/** Строки таблицы «Кто что видит» из notes/plan-2.2.md: ошибка, текст, поломка ли это. */
const TABLE: [string, AppError, string, boolean][] = [
  ['ошибка ввода', answer(400, 'VALIDATION_ERROR'), 'Проверьте заполнение полей', false],
  ['конфликт', answer(409, 'STATUS_CHANGED'), 'Статус уже изменился. Обновите страницу', false],
  ['сессия закончилась', answer(401, 'UNAUTHORIZED'), 'войдите снова', false],
  ['нет прав', answer(403, 'FORBIDDEN'), 'Нет доступа', false],
  ['сервис недоступен', answer(503, 'SERVICE_UNAVAILABLE'), 'Попробуйте через минуту', true],
  ['поломка у нас', answer(500, 'INTERNAL_ERROR'), `на нашей стороне. Сообщите номер ${ID}`, true],
];

describe('кто что видит', () => {
  it.each(TABLE)('%s', (_, error, text, failure) => {
    const supplier = show('supplier', <ErrorAlert error={error} onRetry={() => {}} />);
    const admin = show('admin', <ErrorAlert error={error} onRetry={() => {}} />);
    for (const html of [supplier, admin]) {
      expect(html).toContain(text);
      expect(html.includes('Повторить')).toBe(failure);
    }
    for (const detail of [error.code, 'GET /api/suppliers', 'UTC', 'Скопировать для разработчика']) {
      expect(admin.includes(detail), detail).toBe(failure);
      expect(supplier, detail).not.toContain(detail);
    }
    expect(admin.includes(ID)).toBe(failure);
    expect(admin.includes(`href="/errors?request=${ID}"`)).toBe(failure);
    expect(supplier).not.toContain('/errors');
    expect(supplier.includes(ID)).toBe(error.code === 'INTERNAL_ERROR');
  });

  it('подробности не видит никто, кроме администратора', () => {
    for (const role of ['manager', 'expert', 'approver', 'supplier'] as Role[]) {
      expect(show(role, <ErrorAlert error={answer(500, 'INTERNAL_ERROR')} />), role).not.toContain('Скопировать');
    }
  });

  it('сохранение не предлагает повтор', () => {
    expect(show('admin', <ErrorAlert error={clientError('NETWORK_ERROR')} />)).not.toContain('Повторить');
  });

  it('ошибка в коде страницы', () => {
    const { error } = PageBoundary.getDerivedStateFromError(new TypeError('x is null'));
    for (const role of ['supplier', 'admin'] as Role[]) {
      const html = show(role, <PageCrash error={error!} />);
      for (const text of ['Страница не открылась', 'Обновить', 'На главную']) expect(html).toContain(text);
      expect(html.includes('TypeError: x is null')).toBe(role === 'admin');
    }
    expect(crashError('строка').details).toBe('строка');
  });
});

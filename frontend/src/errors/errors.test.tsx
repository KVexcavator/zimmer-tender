import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ErrorAlert } from './ErrorAlert';
import { errorText, fieldText, serverError } from './appError';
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
    expect(error).toEqual({ code, fields: {}, requestId: null });
    expect(errorText(error)).toBeTruthy();
  });
});

it('компонент показывает текст, а без ошибки ничего', () => {
  expect(renderToString(<ErrorAlert error={serverError(409, { code: 'BIN_TAKEN' })} />)).toContain('Этот БИН уже зарегистрирован');
  expect(renderToString(<ErrorAlert error={null} />)).toBe('');
});

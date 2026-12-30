import { CLIENT_TEXTS, FIELD_TEXTS, NAMED_FIELD_TEXTS, SERVER_TEXTS } from './texts';

type ServerCode = keyof typeof SERVER_TEXTS;
type ClientCode = keyof typeof CLIENT_TEXTS;
type FieldCode = keyof typeof FIELD_TEXTS;

type FieldProblem = { code: string; params?: Record<string, number> };

/** Любая ошибка приложения: ответ сервера, обрыв связи или сбой в браузере. */
export type AppError = {
  code: ServerCode | ClientCode;
  fields: Record<string, FieldProblem>;
  /** Номер обращения, если ответил наш сервер. */
  requestId: string | null;
};

export function clientError(code: ClientCode): AppError {
  return { code, fields: {}, requestId: null };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Ответ прислал не наш сервер (например, nginx) или код нам незнаком. */
function codeByStatus(status: number): ServerCode {
  switch (status) {
    case 401: return 'UNAUTHORIZED';
    case 403: return 'FORBIDDEN';
    case 404: return 'ROUTE_NOT_FOUND';
    case 413: return 'PAYLOAD_TOO_LARGE';
    case 502: case 503: case 504: return 'SERVICE_UNAVAILABLE';
    default: return status >= 400 && status < 500 ? 'BAD_REQUEST' : 'INTERNAL_ERROR';
  }
}

export function serverError(status: number, body: unknown): AppError {
  const answer = isObject(body) ? body : {};
  const known = typeof answer.code === 'string' && Object.hasOwn(SERVER_TEXTS, answer.code);
  const fields: AppError['fields'] = {};
  for (const [name, problem] of Object.entries(isObject(answer.fields) ? answer.fields : {})) {
    if (isObject(problem) && typeof problem.code === 'string') fields[name] = problem as FieldProblem;
  }
  return {
    code: known ? answer.code as ServerCode : codeByStatus(status),
    fields,
    requestId: typeof answer.request_id === 'string' ? answer.request_id : null,
  };
}

export function errorText(error: AppError): string {
  return { ...SERVER_TEXTS, ...CLIENT_TEXTS }[error.code];
}

/** Текст ошибки поля или `undefined`, если с полем всё в порядке. */
export function fieldText(error: AppError | null, name: string): string | undefined {
  if (!error || !Object.hasOwn(error.fields, name)) return undefined;
  const { code, params } = error.fields[name];
  const known: FieldCode = Object.hasOwn(FIELD_TEXTS, code) ? code as FieldCode : 'WRONG';
  const text = NAMED_FIELD_TEXTS[`${name}.${known}`] ?? FIELD_TEXTS[known];
  return text.replace(/\{(\w+)\}/g, (_, key: string) => String(params?.[key] ?? ''));
}

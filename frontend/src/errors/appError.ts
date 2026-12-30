import { CLIENT_TEXTS, DETAIL_LABELS, FIELD_TEXTS, NAMED_FIELD_TEXTS, REPORT_NUMBER, SERVER_TEXTS } from './texts';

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
  at: Date;
  /** Метод и адрес запроса или адрес страницы. */
  request: string | null;
  /** Текст ошибки JavaScript. */
  details: string | null;
};

export function clientError(code: ClientCode, about: { request?: string; details?: string } = {}): AppError {
  return { code, fields: {}, requestId: null, at: new Date(), request: about.request ?? null, details: about.details ?? null };
}

/** Исключение в коде интерфейса. */
export function crashError(thrown: unknown): AppError {
  return clientError('PAGE_CRASHED', { request: globalThis.location?.pathname, details: String(thrown) });
}

/** Сломалось у нас или пропала связь: пользователь не виноват, повтор может помочь. */
export function isFailure({ code }: AppError): boolean {
  return ['INTERNAL_ERROR', 'SERVICE_UNAVAILABLE', 'NETWORK_ERROR', 'PAGE_CRASHED'].includes(code);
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

export function serverError(status: number, body: unknown, request: string | null = null): AppError {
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
    at: new Date(),
    request,
    details: null,
  };
}

export function errorText(error: AppError): string {
  const text = { ...SERVER_TEXTS, ...CLIENT_TEXTS }[error.code];
  if (error.code !== 'INTERNAL_ERROR' || !error.requestId) return text;
  return `${text}. ${REPORT_NUMBER.replace('{id}', error.requestId)}`;
}

/** Строки для администратора. Время в UTC, как в журнале сбоев и выводе контейнера. */
export function errorDetails(error: AppError) {
  const at = `${error.at.toISOString().slice(0, 19).replace('T', ' ')} UTC`;
  const values = { ...error, at };
  return (Object.keys(DETAIL_LABELS) as (keyof typeof DETAIL_LABELS)[])
    .filter((key) => values[key])
    .map((key) => ({ key, label: DETAIL_LABELS[key], value: String(values[key]) }));
}

/** Текст ошибки поля или `undefined`, если с полем всё в порядке. */
export function fieldText(error: AppError | null, name: string): string | undefined {
  if (!error || !Object.hasOwn(error.fields, name)) return undefined;
  const { code, params } = error.fields[name];
  const known: FieldCode = Object.hasOwn(FIELD_TEXTS, code) ? code as FieldCode : 'WRONG';
  const text = NAMED_FIELD_TEXTS[`${name}.${known}`] ?? FIELD_TEXTS[known];
  return text.replace(/\{(\w+)\}/g, (_, key: string) => String(params?.[key] ?? ''));
}

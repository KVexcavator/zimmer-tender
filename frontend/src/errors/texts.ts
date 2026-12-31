/**
 * Все тексты ошибок. Сервер присылает только коды и числа, список кодов в docs/openapi.json.
 *
 * TODO: место для перевода. Чтобы добавить язык, хватит таких же таблиц с другими текстами:
 * сервер и экраны менять не нужно. В тестовом задании перевод не делается.
 */

/** Коды ответа сервера. */
export const SERVER_TEXTS = {
  BAD_REQUEST: 'Запрос составлен неверно, проверьте данные',
  PAYLOAD_TOO_LARGE: 'Слишком много данных в одном запросе',
  UNSUPPORTED_MEDIA_TYPE: 'Такой формат данных не поддерживается',
  ROUTE_NOT_FOUND: 'Такого адреса нет',
  METHOD_NOT_ALLOWED: 'Это действие здесь недоступно',
  VALIDATION_ERROR: 'Проверьте заполнение полей',
  NO_CHANGES: 'Нет изменений',
  INVALID_CURRENT_PASSWORD: 'Неверный текущий пароль',
  UNAUTHORIZED: 'Сессия завершена, войдите снова',
  ACCOUNT_DISABLED: 'Учётная запись отключена',
  INVALID_CREDENTIALS: 'Неверный email или пароль',
  FORBIDDEN: 'Нет доступа',
  PASSWORD_CHANGE_REQUIRED: 'Смените пароль, чтобы продолжить',
  USER_NOT_FOUND: 'Пользователь не найден',
  SUPPLIER_NOT_FOUND: 'Поставщик не найден',
  EMAIL_TAKEN: 'Этот email уже занят',
  BIN_TAKEN: 'Этот БИН уже зарегистрирован',
  CANNOT_DISABLE_SELF: 'Нельзя отключить самого себя',
  CANNOT_CHANGE_OWN_ROLE: 'Нельзя изменить свою роль',
  CANNOT_RESET_OWN_PASSWORD: 'Свой пароль меняйте на странице «Смена пароля»',
  SUPPLIER_ROLE_FIXED: 'Роль поставщика изменить нельзя',
  PROFILE_BLOCKED: 'Профиль заблокирован, изменить его нельзя',
  STATUS_CHANGED: 'Статус уже изменился. Обновите страницу',
  TENDER_TYPE_NOT_FOUND: 'Тип тендера не найден',
  TENDER_TYPE_CHANGED: 'Этот тип уже изменил кто-то другой. Откройте его заново и повторите правку',
  TENDER_TYPE_TITLE_TAKEN: 'Тип с таким названием уже есть',
  SETTINGS_CHANGED: 'Настройки уже изменил кто-то другой. Обновите страницу и повторите правку',
  TOO_MANY_ATTEMPTS: 'Слишком много неудачных попыток, подождите 15 минут',
  INTERNAL_ERROR: 'Что-то пошло не так на нашей стороне',
  SERVICE_UNAVAILABLE: 'Сервис временно недоступен. Попробуйте через минуту',
} as const;

/** Ошибки, которые возникают в браузере. */
export const CLIENT_TEXTS = {
  NETWORK_ERROR: 'Нет связи с сервисом. Проверьте интернет и попробуйте ещё раз',
  PAGE_CRASHED: 'Страница не открылась',
  COPY_FAILED: 'Не удалось скопировать, выделите текст вручную',
  PASSWORDS_DIFFER: 'Пароли не совпадают',
} as const;

/** Добавка к сбою на сервере: по номеру причину находят в журнале сбоев. */
export const REPORT_NUMBER = 'Сообщите номер {id}';

/** Заголовок над ошибкой, если выход не дошёл до сервера. */
export const LOGOUT_FAILED = 'Вы не вышли из системы';

/** Полоса над страницей, пока сервис не отвечает. */
export const SERVICE_DOWN = 'Сервис сейчас не отвечает. Не закрывайте страницу: введённое останется на месте, а это сообщение исчезнет, когда связь вернётся';

/** Подписи технических подробностей, их видит только администратор. */
export const DETAIL_LABELS = {
  code: 'Код',
  requestId: 'Номер обращения',
  at: 'Время',
  request: 'Адрес',
  details: 'Ошибка',
} as const;

/** Коды ошибок полей. Числа из ответа подставляются вместо `{имя}`. */
export const FIELD_TEXTS = {
  REQUIRED: 'Заполните это поле',
  EMAIL_FORMAT: 'Укажите email в виде name@example.kz',
  BIN_FORMAT: 'БИН должен содержать {length} цифр',
  TOO_SHORT: 'Не короче {min} символов',
  SAME_AS_CURRENT: 'Новый пароль должен отличаться от текущего',
  WRONG: 'Неверное значение',
  NOT_ALLOWED: 'Выберите значение из списка',
  TAKEN: 'Уже занято',
  DUPLICATE: 'Уже есть в списке',
  KEY_FORMAT: 'Латинские буквы, цифры и знак _, не больше 40',
  NO_STAGES: 'Добавьте хотя бы один этап',
  REBID_ORDER: 'Переторжка возможна только после коммерческого предложения',
  DAYS_RANGE: 'Укажите срок от {min} до {max} дней',
  EXTENSION_RANGE: 'Укажите порог от {min} до {max} дней',
  PARTICIPANTS_RANGE: 'Укажите число участников от {min} до {max}',
  FILE_SIZE_RANGE: 'Укажите размер от {min} до {max} МБ',
  NOT_SCORED: 'У этого этапа не бывает критериев: баллы ставят только за техническое и коммерческое предложение',
  WEIGHT_RANGE: 'Укажите вес от {min} до {max}',
  WEIGHT_TOTAL: 'Сумма весов всех критериев должна быть ровно 100',
  PRICE_STAGE: 'Ценовой критерий бывает только у коммерческого предложения',
  ONE_PRICE: 'Ценовой критерий может быть только один',
  PRICE_ONLY: 'В переторжке поставщик подаёт только новую цену',
  STAGE_MISSING: 'Такого этапа нет в этом типе тендера',
  STAFF_ONLY: 'Поле поставщика могут видеть только сотрудники',
  TWO_OPTIONS: 'Добавьте не меньше двух вариантов',
  UNKNOWN: 'Такого поля нет в этом типе тендера',
  SINGLE_LINE: 'Введите текст в одну строку',
  INTEGER_FORMAT: 'Введите целое число',
  AMOUNT_FORMAT: 'Укажите сумму в тенге, не меньше нуля',
  DATE_FORMAT: 'Укажите дату с 2000 по 2100 год',
} as const;

/** Уточнения для отдельных полей: `поле.КОД`. */
export const NAMED_FIELD_TEXTS: Partial<Record<`${string}.${keyof typeof FIELD_TEXTS}`, string>> = {
  'full_name.REQUIRED': 'Укажите имя',
  'name.REQUIRED': 'Укажите название компании',
  'title.REQUIRED': 'Укажите название',
  'title.TAKEN': SERVER_TEXTS.TENDER_TYPE_TITLE_TAKEN,
  'reason.REQUIRED': 'Укажите причину решения',
  'role.NOT_ALLOWED': 'Выберите роль сотрудника',
  'current_password.WRONG': SERVER_TEXTS.INVALID_CURRENT_PASSWORD,
  'email.TAKEN': SERVER_TEXTS.EMAIL_TAKEN,
  'bin.TAKEN': SERVER_TEXTS.BIN_TAKEN,
};

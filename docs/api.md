# API

Интерфейс работает через тот же REST API, другого пути к данным нет. Полное описание запросов и ответов: файл [openapi.json](openapi.json) или адрес `/api/openapi.json` запущенной площадки. Файл открывается в Swagger Editor, Postman и подобных программах.

## Методы

| Метод | Адрес | Что делает | Кому доступен |
| --- | --- | --- | --- |
| GET | `/api/health` | Работают ли база и хранилище | Всем |
| POST | `/api/auth/register` | Регистрация поставщика | Всем |
| POST | `/api/auth/login` | Вход | Всем |
| POST | `/api/auth/refresh` | Продление сессии | По refresh-cookie |
| POST | `/api/auth/logout` | Выход из всех сессий | Вошедшим |
| GET | `/api/auth/me` | Текущий пользователь | Вошедшим |
| POST | `/api/auth/password` | Смена своего пароля | Вошедшим |
| GET, PUT | `/api/supplier/profile` | Свой профиль | Поставщику |
| GET | `/api/suppliers` | Список поставщиков | Менеджеру, администратору |
| GET | `/api/suppliers/{id}` | Карточка поставщика | Менеджеру, администратору |
| POST | `/api/suppliers/{id}/decision` | Решение об аккредитации | Менеджеру |
| GET, POST | `/api/admin/users` | Список и создание сотрудников | Администратору |
| PATCH | `/api/admin/users/{id}` | Изменение пользователя | Администратору |
| POST | `/api/admin/users/{id}/reset-password` | Сброс пароля | Администратору |
| GET | `/api/admin/audit` | Журнал действий с фильтрами | Администратору |
| GET | `/api/admin/errors` | Журнал сбоев, поиск по номеру обращения | Администратору |
| GET | `/api/admin/system` | Подробное состояние системы | Администратору |
| GET, POST | `/api/admin/categories` | Список и создание категорий закупок | Администратору |
| PATCH | `/api/admin/categories/{id}` | Переименование, отключение и включение категории | Администратору |
| GET, PUT | `/api/admin/settings` | Настройки площадки | Администратору |
| GET, POST | `/api/admin/tender-types` | Список и создание типов тендеров | Администратору |
| PUT | `/api/admin/tender-types/{id}` | Новая версия типа тендера | Администратору |

## Как обращаться

```bash
curl -X POST http://localhost:8080/api/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"manager@example.kz","password":"Test1234!"}'
```

В ответе придёт `access_token`. Дальше он передаётся в заголовке:

```bash
curl http://localhost:8080/api/suppliers -H 'Authorization: Bearer <access_token>'
```

## Ошибки

Все ошибки API приходят в одном формате, тексты по кодам показывает интерфейс:

```json
{
  "code": "VALIDATION_ERROR",
  "fields": { "bin": { "code": "BIN_FORMAT", "params": { "length": 12 } } },
  "request_id": "7f3a9c21"
}
```

Подробнее: [Ошибки и сбои](errors.md).

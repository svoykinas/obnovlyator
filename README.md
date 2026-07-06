# Obnovlyator

Автоматическое ежедневное обновление конфигурации 1С из хранилища для одной серверной информационной базы.

Приложение на Rust состоит из **Windows-службы** (расписание и пайплайн обновления) и **окна UI** (статус и ручной запуск). Служба и UI обмениваются данными через HTTP API на `localhost`.

## Возможности

- Автозапуск обновления каждый день в **07:00** (часовой пояс машины)
- Ручной запуск из UI в любое время
- Завершение активных сеансов через **V83.COMConnector**
- Загрузка конфигурации из хранилища: bind → update cfg → UpdateDBCfg
- Smoke-test запуска базы через **ENTERPRISE**
- Уведомления по почте через **Outlook COM** (OK / FAIL / KILLED)
- Дедлайн **08:30** для автоматического прогона: принудительное завершение `1cv8.exe`
- Статусы в UI: `Idle`, `Running`, `Success`, `Failed`, `Killed`

## Структура проекта

```
Обновлятор/
├── Cargo.toml              # Rust workspace
├── config.toml.example     # образец конфигурации
├── build.ps1               # сборка release
├── scripts/
│   └── install-service.ps1 # установка Windows-службы
└── crates/
    ├── common/             # конфиг, статусы, пути
    ├── core/               # пайплайн обновления (1cv8, COM, Outlook)
    ├── service/            # Windows Service + HTTP API
    └── ui/                 # окно (egui)
```

## Требования

- Windows 10/11
- [Rust](https://rustup.rs/) (toolchain `stable-x86_64-pc-windows-gnu`)
- MinGW-w64 **WinLibs** (для линковки GNU-сборки)
- 1С:Предприятие **8.3.23.1865** (или совместимая версия)
- Установленный **Microsoft Outlook** (для отправки писем)
- Права администратора кластера 1С для COMConnector

## Сборка

Из-за ограничений MinGW linker артефакты сборки размещаются в ASCII-пути:

```
C:\Dev\obnovlyator-target\release\
```

```powershell
cd C:\Cursor\Обновлятор
.\build.ps1
```

Бинарники после сборки:

| Файл | Назначение |
|------|------------|
| `obnovlyator-service.exe` | Windows-служба + HTTP API |
| `obnovlyator-ui.exe` | Окно управления |

## Конфигурация

Скопируйте образец и заполните пароли:

```powershell
mkdir $env:ProgramData\Obnovlyator -Force
copy config.toml.example $env:ProgramData\Obnovlyator\config.toml
notepad $env:ProgramData\Obnovlyator\config.toml
```

Путь конфигурации: `%ProgramData%\Obnovlyator\config.toml`

Основные секции:

| Секция | Описание |
|--------|----------|
| `[database]` | Сервер, имя базы, пользователь и пароль ИБ |
| `[repository]` | URL хранилища (`tcp://...`), логин и пароль |
| `[schedule]` | `auto_time` (07:00) и `deadline` (08:30) |
| `[platform]` | Путь к `bin` каталогу платформы 1С |
| `[service]` | Порт HTTP API (по умолчанию 17845) |

Файл `config.toml` не должен попадать в git — он содержит секреты.

## Установка службы

Запустите PowerShell **от имени администратора**:

```powershell
cd C:\Cursor\Обновлятор
.\scripts\install-service.ps1
```

Служба регистрируется как:

- **Имя:** `ObnovlyatorService`
- **Отображаемое имя:** Obnovlyator 1C Updater
- **Тип запуска:** Automatic

### Отладка без службы

```powershell
C:\Dev\obnovlyator-target\release\obnovlyator-service.exe --console
```

### UI

```powershell
C:\Dev\obnovlyator-target\release\obnovlyator-ui.exe
```

## Сценарий обновления

```
07:00 (или кнопка «Запустить»)
  → V83.COMConnector: завершение сеансов базы
  → пауза 30 сек
  → 1cv8 DESIGNER: ConfigurationRepositoryBindCfg
  → 1cv8 DESIGNER: ConfigurationRepositoryUpdateCfg
  → 1cv8 DESIGNER: UpdateDBCfg -force
  → 1cv8 ENTERPRISE: smoke-test (exit code 0)
  → письмо через Outlook

08:30 (только для автозапуска)
  → если ещё выполняется: taskkill 1cv8.exe → статус Killed → письмо
```

## Правила расписания

| Ситуация | Поведение |
|----------|-----------|
| 07:00–07:01, сегодня ещё не запускали | автоматический старт |
| Компьютер был выключен, сейчас > 07:00 | автозапуск **не** выполняется |
| Перезапуск службы после 07:00 | автозапуск **не** выполняется |
| Кнопка в UI | **всегда** доступна, правила 07:00 не действуют |

## HTTP API

| Метод | Путь | Описание |
|-------|------|----------|
| GET | `/status` | Текущий статус и сообщение |
| POST | `/run` | Ручной запуск обновления |

Пример:

```powershell
Invoke-RestMethod http://127.0.0.1:17845/status
Invoke-RestMethod -Method POST http://127.0.0.1:17845/run
```

## Известные ограничения

1. **Outlook из службы.** Служба по умолчанию работает как `LOCAL SYSTEM` — Outlook-профиль пользователя недоступен. Если письма не отправляются, переключите службу на вашу учётную запись в `services.msc` → «Вход в систему».

2. **COMConnector.** Завершение сеансов идёт через `ConnectAgent("tcp://<server>:1540")`. Если RAS на другом порту — потребуется доработка конфига.

3. **Кириллица в пути проекта.** Сборка через MinGW требует ASCII-путь для `target` (`C:\Dev\obnovlyator-target`).

4. **Бэкап и логирование.** В текущей версии не реализованы — по проектному решению.

## Управление службой

```powershell
Get-Service ObnovlyatorService
Stop-Service ObnovlyatorService
Start-Service ObnovlyatorService
Restart-Service ObnovlyatorService
sc.exe delete ObnovlyatorService   # удаление (от администратора)
```

Если `Restart-Service` выдаёт **1061** или «служба не останавливается»:

1. Убедитесь, что установлена свежая сборка (исправлена корректная остановка).
2. Переустановите службу **от администратора**:

```powershell
.\scripts\install-service.ps1
```

3. Или принудительно:

```powershell
Stop-Process -Name obnovlyator-service -Force
Start-Service ObnovlyatorService
```

Служба запущена под учётной записью пользователя — остановка/перезапуск из PowerShell без прав администратора может быть запрещена политикой Windows.

## Переменные окружения

| Переменная | Значение по умолчанию |
|------------|----------------------|
| `RUSTUP_HOME` | `%USERPROFILE%\.rustup` |
| `CARGO_HOME` | `%USERPROFILE%\.cargo` |
| `CARGO_TARGET_DIR` | `C:\Dev\obnovlyator-target` |

## Лицензия

MIT

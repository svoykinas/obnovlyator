# Obnovlyator

**Obnovlyator** — утилита на Rust для автоматического ежедневного обновления конфигурации 1С:Предприятие из хранилища конфигураций.

Подходит для одной **серверной** информационной базы на Windows. Состоит из фоновой **Windows-службы** (расписание, пайплайн обновления) и **окна UI** (статус и ручной запуск). Компоненты обмениваются данными через HTTP API на `127.0.0.1`.

## Возможности

- Автозапуск обновления в **07:00** (часовой пояс машины)
- Ручной запуск из UI в любое время
- Завершение сеансов базы через **`rac.exe`** (порт RAS, по умолчанию 1545)
- Обновление из хранилища: `ConfigurationRepositoryUpdateCfg` → `UpdateDBCfg`
- Опциональный bind к хранилищу (`bind_before_update`, по умолчанию выключен)
- Проверка успеха DESIGNER по **логу `/Out`**, а не только по exit code (1С часто возвращает код 1 при успехе)
- Smoke-test запуска базы через **ENTERPRISE**
- Уведомления по почте через **Outlook COM** (OK / FAIL / KILLED)
- Дедлайн **08:30** для автопрогона: принудительное завершение `1cv8.exe`
- Статусы в UI: `Idle`, `Running`, `Success`, `Failed`, `Killed`

## Архитектура

```
┌─────────────────┐     HTTP API      ┌──────────────────────┐
│  obnovlyator-ui │ ◄──────────────► │ obnovlyator-service  │
│  (egui, Win32)  │   :17845/status   │  (Windows Service)   │
└─────────────────┘                   └──────────┬───────────┘
                                                   │
                     ┌─────────────────────────────┼─────────────────────────────┐
                     ▼                             ▼                             ▼
               rac.exe                      1cv8 DESIGNER                   Outlook COM
          (kill sessions)              (update cfg + DB)                    (email)
```

### Структура репозитория

```
Обновлятор/
├── Cargo.toml
├── config.toml.example
├── build.ps1
├── scripts/
│   ├── install-service.ps1
│   ├── restart-service.ps1
│   └── test-designer.ps1
└── crates/
    ├── common/    # конфиг, статусы
    ├── core/     # пайплайн (rac, 1cv8, Outlook)
    ├── service/  # Windows Service + HTTP API
    └── ui/       # окно egui
```

## Требования

- Windows 10/11
- [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-gnu`)
- MinGW-w64 **WinLibs** (для линковки)
- 1С:Предприятие **8.3.20+** (тестировалось на 8.3.23.1865)
- `rac.exe` и `1cv8.exe` в каталоге платформы
- **Microsoft Outlook** (для писем)
- Права администратора кластера 1С (для `rac session`)

## Сборка

Из-за ограничений MinGW linker используйте ASCII-путь для `target`:

```
C:\Dev\obnovlyator-target\release\
```

```powershell
.\build.ps1
```

| Файл | Назначение |
|------|------------|
| `obnovlyator-service.exe` | Windows-служба + HTTP API |
| `obnovlyator-ui.exe` | Окно управления |

## Конфигурация

```powershell
mkdir $env:ProgramData\Obnovlyator -Force
copy config.toml.example $env:ProgramData\Obnovlyator\config.toml
notepad $env:ProgramData\Obnovlyator\config.toml
```

Путь: `%ProgramData%\Obnovlyator\config.toml`

| Секция | Параметры |
|--------|-----------|
| `[database]` | `server`, `reference`, `user`, `password`, `ras_port` (1545) |
| `[repository]` | `url`, `user`, `password`, `bind_before_update` (false) |
| `[schedule]` | `auto_time`, `deadline` |
| `[platform]` | `bin_dir` — путь к `bin` платформы 1С |
| `[service]` | `api_port` (17845) |

**Строка подключения к базе:** `server\reference` (например `my-server\my_base`), не `Srvr=...;Ref=...`.

Файл `config.toml` с паролями **не коммитится** — только `config.toml.example` с плейсхолдерами.

## Установка службы

PowerShell **от имени администратора**:

```powershell
.\scripts\install-service.ps1
```

| Параметр | Значение |
|----------|----------|
| Имя службы | `ObnovlyatorService` |
| Тип запуска | Automatic |

Отладка без службы:

```powershell
.\target\release\obnovlyator-service.exe --console
.\target\release\obnovlyator-ui.exe
```

## Сценарий обновления

```
07:00 (или кнопка «Запустить»)
  → rac: terminate сеансов базы (ras_port, обычно 1545)
  → пауза 30 сек
  → [опционально] DESIGNER: BindCfg (если bind_before_update = true)
  → DESIGNER: ConfigurationRepositoryUpdateCfg -force -revised
  → DESIGNER: UpdateDBCfg -force
  → ENTERPRISE: smoke-test
  → письмо через Outlook

08:30 (только автозапуск)
  → taskkill 1cv8.exe → статус Killed
```

Логи DESIGNER: `%ProgramData%\Obnovlyator\logs\*.log`

## Расписание

| Ситуация | Поведение |
|----------|-----------|
| 07:00–07:01, сегодня ещё не запускали | автостарт |
| Компьютер был выключен, сейчас > 07:00 | автозапуск **не** выполняется |
| Кнопка в UI | **всегда** доступна |

## HTTP API

```powershell
Invoke-RestMethod http://127.0.0.1:17845/status
Invoke-RestMethod -Method POST http://127.0.0.1:17845/run
```

UI использует `reqwest` с `no_proxy()` — корпоративный прокси не блокирует `localhost`.

## Известные ограничения

1. **Outlook из службы** — под `LOCAL SYSTEM` письма могут не уходить. Запускайте службу под учёткой с профилем Outlook.
2. **Блокировка конфигуратором** — если база открыта в Конфигураторе на другой машине, DESIGNER завершится с ошибкой в логе.
3. **Кириллица в пути проекта** — `CARGO_TARGET_DIR` должен быть ASCII (`C:\Dev\obnovlyator-target`).
4. **Прокси** — UI обходит прокси для localhost; служба не затронута.
5. **Бэкап БД** — не реализован.

## Управление службой

```powershell
Restart-Service ObnovlyatorService   # от администратора
.\scripts\restart-service.ps1
.\scripts\test-designer.ps1 -Step update   # ручной тест шага DESIGNER
```

## Переменные окружения

| Переменная | По умолчанию |
|------------|--------------|
| `CARGO_TARGET_DIR` | `C:\Dev\obnovlyator-target` |

## Лицензия

MIT

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/bridge-dark.svg">
  <img src="media/bridge-light.svg" alt="native. / bridge" width="100%">
</picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="media/logo-dark.svg"><img src="media/logo-light.svg" width="24" height="24" alt=""></picture> Снял фрагмент в одном приложении, вернул его из истории в другом. Bridge задуман для таких переходов между инструментами.

Rust-библиотека и локальный диспетчер команд. Отдельный пользовательский установщик для Bridge не публикуется. · [Предложить сценарий](https://github.com/native-rs/bridge/issues/new)

## Для чего нужен Bridge

- **Связать привычные действия.** Продолжать то, что начал в одной утилите, в другой. Например, вернуться к снимку через историю буфера.
- **Дать приложениям вход из Windows.** Повторно использовать рабочие сочетания клавиш и системные точки входа там, где это уместно.
- **Собирать инструменты по одному.** Связывать установленные приложения, сохраняя возможность пользоваться каждым отдельно.

## Что уже есть

Crate `native-bridge`: окно сообщений для фонового процесса, глобальные сочетания клавиш, локальный канал Named Pipe в пределах сессии пользователя, единственный экземпляр, автозапуск, значок в области уведомлений, определение темы и оформление окна через DWM. Состав модулей и то, что проверено тестами, описаны в [ARCHITECTURE.md](ARCHITECTURE.md).

```sh
cargo test --locked
```

## Пример

**Открыть файл через Peek.** На Windows Server [проверка с установленным Peek 0.1.1](https://github.com/native-rs/bridge/pull/7) сравнивает открытие напрямую, через диспетчер и без запущенного диспетчера. Это проверка конкретной версии и операции, а не всего рабочего стола Windows 11.

[Подтверждение состояния Win+V и Win+Shift+S](docs/runtime-binding.md) описывает отдельный обмен Hub с Clip и Срезом. Он не требует Shell. Готовые программы и их установщики находятся в [каталоге](https://github.com/native-rs#скачать).

## В составе native.

[Срез](https://github.com/native-rs/srez) · [Clip](https://github.com/native-rs/clip)

[Весь каталог](https://github.com/native-rs#компоненты)

## Диспетчер команд

`cargo run --bin native-host -- --serve` включает локальный обмен. В другом терминале `cargo run --bin native-host -- --probe` проверяет чтение каталога. Автозагрузка не включается. [Архитектура и ограничения](ARCHITECTURE.md)

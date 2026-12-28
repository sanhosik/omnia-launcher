<div align="center">
  <h1>Omnia Launcher</h1>
  <p><strong>Minecraft Java Edition launcher</strong></p>
  <p><strong>2.0.0 — аккаунты и скины </strong></p>
  <p>
    <a href="https://github.com/sanhosik/omnia-launcher/releases">Releases</a> ·
    <a href="https://github.com/sanhosik/omnia-launcher/issues">Issues</a>
  </p>
</div>

> **Статус:** версия 2.0.0 готова к использованию.

## О проекте

Omnia Launcher — лаунчер для Minecraft: Java Edition. Проект объединяет управление игровыми сборками, установку загрузчиков и модификаций, вход через Microsoft и собственную систему Omnia Account.

## Возможности

- **Игровые сборки:** создание и управление отдельными экземплярами Minecraft.
- **Загрузчики:** Vanilla, Fabric, Quilt, Forge и NeoForge — при наличии совместимой версии игры и загрузчика.
- **Модификации:** поиск и установка доступного контента через Modrinth.
- **Java Runtime:** определение необходимой версии Java и установка runtime средствами лаунчера.
- **Microsoft Account:** авторизация для лицензированной Minecraft Java Edition.
- **Omnia Account:** собственная учётная запись лаунчера и офлайн-профиль для запуска игры.
- **Кастомизация скинов:** загрузка скина для Microsoft-профиля или сохранение скина Omnia Offline.
- **3D-предпросмотр:** отображение персонажа с idle-анимацией.
- **Схематики:** пока что в разработке. релиз отложился из-за небольших проблем.
- **Автообновление:** обновления приложения через Tauri Updater.

### Важно об офлайн-режиме и скинах

Офлайн-профиль не заменяет Microsoft-аутентификацию на серверах, использующих `online-mode`. Подключение возможно только к серверам, которые допускают офлайн-профили.

Офлайн-скин будет виден другим игрокам только на серверах, где настроена совместимая серверная система скинов (например, соответствующий плагин или мод). Сам лаунчер не может заставить неподдерживающий сервер передавать офлайн-скины.

Для установки скина в официальный Microsoft-профиль требуется действительная авторизация и доступ к Minecraft Services.

## Технологии

- [Tauri 2](https://v2.tauri.app/)
- Rust
- React и TypeScript
- Vite
- [skinview3d](https://github.com/bs-community/skinview3d)
- Backend: Node.js, Express и PostgreSQL

## Установка

Готовые сборки публикуются на странице [GitHub Releases](https://github.com/sanhosik/omnia-launcher/releases).

На текущем этапе подготовки релиза основной проверяемый пакет — Windows x64. Поддержка других платформ и архитектур не должна считаться подтверждённой, пока для них не опубликованы и не протестированы отдельные сборки.

## Обратная связь

Сообщения об ошибках и предложения можно отправлять через Discord `sanhosik` Telegram `@xd_sanhosik`

## Отказ от аффилиации

Omnia Launcher — независимый проект. Он не является официальным продуктом Mojang Studios или Microsoft и не связан с ними.

## Скриншоты
<img width="1920" height="1080" alt="Снимок экрана (44)" src="https://github.com/user-attachments/assets/d6babf75-2fbf-4d7c-bdef-a3e054c267a0" />
<img width="1920" height="1080" alt="Снимок экрана (43)" src="https://github.com/user-attachments/assets/caeac419-dedb-4621-bd29-893117a3738a" />
<img width="1920" height="1080" alt="Снимок экрана (42)" src="https://github.com/user-attachments/assets/f47e2bfe-64d8-48ec-811e-f30d72525b56" />
<img width="1920" height="1080" alt="Снимок экрана (41)" src="https://github.com/user-attachments/assets/a83c7be6-1f0f-45d4-bd5d-c0f6afda59e7" />
<img width="1920" height="1080" alt="Снимок экрана (45)" src="https://github.com/user-attachments/assets/1270088a-ef62-45da-8798-f9faf81f8919" />

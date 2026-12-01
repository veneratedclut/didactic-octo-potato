# Neon Survivor

Аркадный выживач на Rust + macroquad: веди корабль мышкой, пальцем или WASD, он стреляет сам. Собирай звёзды, выбирай улучшения, переживи волну и победи босса — он приходит каждую минуту.

Боссы по кругу: **Страж** (кольца пуль), **Таран** (рывок по линии), **Улей** (спираль и рой). С 4-го босса цикл повторяется сильнее.

## Сборка

```
cargo run --release                                        # десктоп
cargo build --release --target x86_64-pc-windows-gnu       # Windows .exe
docker run --rm -v $(pwd):/root/src -w /root/src notfl3/cargo-apk cargo quad-apk build --release   # Android .apk
```

Для Android нужен Rust новее, чем в образе `notfl3/cargo-apk` (macroquad 0.4.14 требует ≥ 1.82): внутри образа выполни `rustup default stable && rustup target add armv7-linux-androideabi aarch64-linux-android`. Lock-файл должен быть версии 3.

Отладка: `NEON_DEBUG_BOSS=<n>` запускает забег прямо перед боссом номер n.

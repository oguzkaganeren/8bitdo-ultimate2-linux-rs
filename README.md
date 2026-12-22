# 8BitDo Ultimate 2 Linux (Rust + GPUI Kit)

[MiguelSanzBr/8bitdo-ultimate2-linux](https://github.com/MiguelSanzBr/8bitdo-ultimate2-linux) protokolünden esinlenerek, Windows **8BitDo Ultimate Software V2** arayüzü ve işlevselliğiyle **Rust** ve **gpui-kit (`1.1.0`)** kullanılarak geliştirilen masaüstü yapılandırıcı.

## Özellikler

- **Otomatik Bağlantı (udev kuralı kurulumu yok)**: Uygulama açıldığında `/sys/class/hidraw` taranır ve erişilebilir olan **USB** (`2dc8:310b`), **2.4GHz Dongle** (`2dc8:6013`, `2dc8:3013`) veya **Bluetooth / DInput** (`2dc8:6012`, `2dc8:3106`, `2dc8:6007`, `2dc8:3012`) kontrolcüsü otomatik bağlanır. XInput keepalive düğümü (`/dev/input/js*` veya `event*`) otomatik açık tutulur.
- **Profiles**: 3 donanım profil slotu (`Slot 1–3`), aktif etme/devre dışı bırakma, sıfırlama ve kontrolcüye yazma (`Sync to Controller`).
- **Mapping**: Ön (**Front**) ve arka (**Back**) kontrolcü görünümü, çizgili tuş etiketleri ve tüm tuşlar için yeniden atama (`A/B/X/Y`, `LB/RB/LT/RT`, `L3/R3`, D-Pad, `PR/PL`, `L4/R4`, `Turbo`, `Screenshot` vb.).
- **Macros**: Slot başına 4 makro, **Single / Repeat / Loop** modları, **Use uniform interval time (ms)** seçeneği ve görsel adım zinciri düzenleyici.
- **Stick**: Sol/sağ analog stick için iç ölü bölge (**Inner Dead Zone**), dış menzil (**Outer Range**), eksen ters çevirme ve stick/D-pad takası.
- **Trigger**: L/R tetik menzil ayarı (`0–100%`), üstten görünüm mavi yay göstergeleri, **Swap LT and RT (L2 / R2)** ve **Trigger Impulse Rumble**.
- **Vibration**: Sol/sağ gövde motoru ve tetik titreşim şiddeti.
- **RGB**: **Default / Custom** sekmeleri, **Fire Ring** (Dynamic), **Tracing RGB** (Hotwheel), **Custom** (24 LED), **Off**, hız ve renk paleti.
- **Motion**: 6-eksen gyro hassasiyeti, dead zone compensation, aktivasyon tuşu, trigger mode (`Hold`/`Toggle`) ve hedef stick seçimi.
- **Device & Live Input**: Firmware sürümleri, pil yüzdesi, bağlantı türü ve canlı girdi izleyici.

## Çalıştırma

```bash
cargo run
```

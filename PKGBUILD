# Maintainer: Oguz Kagan Eren <oguzkaganeren@gmail.com>

pkgname=8bitdo-ultimate2-linux-rs-bin
pkgver=0.1.0
pkgrel=1
pkgdesc="Native Linux desktop configurator for 8BitDo Ultimate 2 controllers (Rust + GPUI Kit)"
arch=('x86_64')
url="https://github.com/oguzkaganeren/8bitdo-ultimate2-linux-rs"
license=('GPL-3.0-or-later')
provides=('8bitdo-ultimate2-linux-rs' 'ultimate2-gpui')
conflicts=('8bitdo-ultimate2-linux-rs' 'ultimate2-gpui')
depends=(
  'desktop-file-utils'
  'fontconfig'
  'freetype2'
  'libxkbcommon'
  'libxkbcommon-x11'
  'vulkan-icd-loader'
)
install=${pkgname}.install
source=("https://github.com/oguzkaganeren/8bitdo-ultimate2-linux-rs/releases/download/v${pkgver}/8bitdo-ultimate2-linux-rs-v${pkgver}-linux-x86_64.tar.gz")
sha256sums=('SKIP')

package() {
  install -Dm755 "${srcdir}/ultimate2-gpui" \
    "${pkgdir}/usr/bin/ultimate2-gpui"

  install -Dm644 "${srcdir}/ultimate2-gpui.desktop" \
    "${pkgdir}/usr/share/applications/ultimate2-gpui.desktop"

  install -Dm644 "${srcdir}/99-8bitdo-ultimate2.rules" \
    "${pkgdir}/usr/lib/udev/rules.d/99-8bitdo-ultimate2.rules"
}

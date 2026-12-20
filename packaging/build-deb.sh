#!/usr/bin/env bash
# Build AliveID OS packages (no root needed):
#   aliveid-core      Rust CLI + powerd + root helpers, C# settings app, systemd units, polkit policy
#   aliveid-branding  logo icons, the Plymouth boot screen and the GRUB menu theme
#
#   ./packaging/build-deb.sh          → dist/aliveid-core_<ver>_amd64.deb, dist/aliveid-branding_<ver>_all.deb
#
# Install:  sudo apt install ./dist/aliveid-core_*.deb ./dist/aliveid-branding_*.deb
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."
ROOT="$PWD"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
DIST="$ROOT/dist"
STAGE="$ROOT/target/deb"
rm -rf "$STAGE" && mkdir -p "$DIST" "$STAGE"

echo "==> Rust (release)"
cargo build --release --workspace --exclude xtask
cargo test --workspace --exclude xtask -q

echo "==> branding"
cargo xtask branding >/dev/null

echo "==> C# settings app (self-contained, linux-x64)"
dotnet publish apps/AliveID.Settings -c Release -r linux-x64 --self-contained true \
  -p:PublishSingleFile=false -p:DebugType=None -o "$STAGE/settings-publish" -v quiet

# ---------------------------------------------------------------- aliveid-core
P="$STAGE/aliveid-core"
install -Dm755 target/release/aliveid                    "$P/usr/bin/aliveid"
install -Dm755 target/release/aliveid-powerd             "$P/usr/bin/aliveid-powerd"
install -Dm755 target/release/aliveid-charge-limit       "$P/usr/libexec/aliveid/aliveid-charge-limit"
install -Dm755 target/release/aliveid-nvidia-fix         "$P/usr/libexec/aliveid/aliveid-nvidia-fix"
mkdir -p "$P/usr/lib/aliveid"
cp -a "$STAGE/settings-publish" "$P/usr/lib/aliveid/settings"
find "$P/usr/lib/aliveid" -type d -exec chmod 755 {} + -o -type f -exec chmod 644 {} +
chmod 755 "$P/usr/lib/aliveid/settings/AliveID.Settings" "$P/usr/lib/aliveid/settings/createdump"
install -Dm644 data/systemd/user/aliveid-powerd.service         "$P/usr/lib/systemd/user/aliveid-powerd.service"
install -Dm644 data/systemd/system/aliveid-charge-limit.service "$P/usr/lib/systemd/system/aliveid-charge-limit.service"
install -Dm644 data/polkit/org.aliveid.policy                   "$P/usr/share/polkit-1/actions/org.aliveid.policy"
install -Dm644 data/applications/org.aliveid.Settings.desktop   "$P/usr/share/applications/org.aliveid.Settings.desktop"
install -Dm644 README.md "$P/usr/share/doc/aliveid-core/README.md"

mkdir -p "$P/DEBIAN"
cat > "$P/DEBIAN/control" <<EOF
Package: aliveid-core
Version: $VERSION
Section: admin
Priority: optional
Architecture: amd64
Maintainer: AliveID OS <noreply@aliveid.invalid>
Depends: power-profiles-daemon, upower, pkexec | policykit-1, libgtk-4-1 (>= 4.14), libadwaita-1-0 (>= 1.5)
Recommends: aliveid-branding
Installed-Size: $(du -sk "$P" | cut -f1)
Description: AliveID OS hardware integration for the Legion Pro 5 16IAX10H
 Performance modes, automatic power switching on charger plug/unplug,
 battery charge limit, NVIDIA kernel-module guard, game compatibility check,
 and the AliveID Settings app.
EOF
cat > "$P/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    systemctl daemon-reload || true
    systemctl enable --now aliveid-charge-limit.service || true
    systemctl --global enable aliveid-powerd.service || true
    echo "AliveID: 다음 로그인부터 aliveid-powerd가 자동으로 시작돼요 (지금 시작: systemctl --user start aliveid-powerd)"
fi
EOF
cat > "$P/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ]; then
    systemctl --global disable aliveid-powerd.service || true
    systemctl disable aliveid-charge-limit.service || true
fi
EOF
chmod 755 "$P/DEBIAN/postinst" "$P/DEBIAN/prerm"
dpkg-deb --root-owner-group -Zxz --build "$P" "$DIST/aliveid-core_${VERSION}_amd64.deb"

# ---------------------------------------------------------------- aliveid-branding
B="$STAGE/aliveid-branding"
T="$B/usr/share/plymouth/themes/aliveid"
for f in aliveid.plymouth aliveid.script logo.png progress-track.png progress-fill.png; do
  install -Dm644 "branding/plymouth/aliveid/$f" "$T/$f"
done
(cd branding/build/icons && find . -name '*.png' -exec install -Dm644 {} "$B/usr/share/icons/{}" \;)
install -Dm644 branding/logo.svg "$B/usr/share/icons/hicolor/scalable/apps/org.aliveid.Settings.svg"
install -Dm644 branding/build/wordmark.png "$B/usr/share/aliveid/wordmark.png"
# GRUB: theme lives in /usr/share; postinst copies it to /boot, which GRUB can read even with a separate /boot
G="$B/usr/share/grub/themes/aliveid"
(cd branding/build/grub/aliveid && find . -type f -exec install -Dm644 {} "$G/{}" \;)
install -Dm644 branding/grub/aliveid.cfg "$B/etc/default/grub.d/aliveid.cfg"

mkdir -p "$B/DEBIAN"
cat > "$B/DEBIAN/control" <<EOF
Package: aliveid-branding
Version: $VERSION
Section: misc
Priority: optional
Architecture: all
Maintainer: AliveID OS <noreply@aliveid.invalid>
Depends: plymouth, plymouth-label, initramfs-tools, grub2-common
Installed-Size: $(du -sk "$B" | cut -f1)
Description: AliveID OS logo, icons, boot menu and boot screen
 GRUB menu theme (entries named "AliveID OS", Korean-capable font) and a
 Plymouth boot theme: identity ring with a heartbeat, breathing while the system starts.
EOF
echo /etc/default/grub.d/aliveid.cfg > "$B/DEBIAN/conffiles"
cat > "$B/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    update-alternatives --install /usr/share/plymouth/themes/default.plymouth default.plymouth \
        /usr/share/plymouth/themes/aliveid/aliveid.plymouth 150
    update-alternatives --set default.plymouth /usr/share/plymouth/themes/aliveid/aliveid.plymouth
    gtk-update-icon-cache -q /usr/share/icons/hicolor 2>/dev/null || true
    rm -rf /boot/grub/themes/aliveid
    mkdir -p /boot/grub/themes
    cp -r /usr/share/grub/themes/aliveid /boot/grub/themes/aliveid
    update-initramfs -u
    if command -v update-grub >/dev/null; then update-grub; fi
fi
EOF
cat > "$B/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ]; then
    update-alternatives --remove default.plymouth /usr/share/plymouth/themes/aliveid/aliveid.plymouth
    update-initramfs -u || true
fi
EOF
cat > "$B/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ] || [ "$1" = purge ]; then
    rm -rf /boot/grub/themes/aliveid
    if command -v update-grub >/dev/null; then update-grub || true; fi
fi
EOF
chmod 755 "$B/DEBIAN/postinst" "$B/DEBIAN/prerm" "$B/DEBIAN/postrm"
dpkg-deb --root-owner-group -Zxz --build "$B" "$DIST/aliveid-branding_${VERSION}_all.deb"

echo
ls -lh "$DIST"

# Two ways to build this spec:
#
# - From a checkout (local builds and the release workflow). From the repository root:
#     rpmbuild -bb packaging/proton-drive-linux.spec --define "git_dir $PWD" ...
#   %build needs network so Cargo can fetch crates.io and Git dependencies.
# - From the release tarballs (COPR, .github/workflows/copr.yml), when git_dir is not
#   defined. Source1 holds every crate, so the build runs offline.
#
# --define "axion 1" builds axion-drive-linux instead: the same programs built with
# `--features pdfs-cli/axion,pdfs-gui/axion`, for self-hosted Axion servers. It installs
# the same files as proton-drive-linux, so the two conflict. narrrl/axion-drive-linux
# releases it.

%global debug_package %{nil}
# Match Arch PKGBUILD `!lto` — LTO has broken some GTK/Rust links in practice.
%global _lto_cflags %{nil}

%{!?version: %global version 4.5.0}
%global forge https://github.com/narrrl/proton-drive-linux
# Files come from the checkout, or from the unpacked tag archive.
%global src %{?git_dir}%{!?git_dir:.}
%global srcname proton-drive-linux

%if 0%{?axion}
Name:           axion-drive-linux
Summary:        Drive client for Linux, Axion build, for self-hosted Axion servers
%else
Name:           proton-drive-linux
Summary:        Unofficial Proton Drive client for Linux (FUSE, CLI, GTK4 app + tray)
%endif
Version:        %{version}
Release:        1%{?dist}
License:        MIT
URL:            https://proton-drive.narl.io
ExclusiveArch:  x86_64
%if 0%{!?git_dir:1}
Source0:        %{forge}/archive/refs/tags/v%{version}.tar.gz#/%{srcname}-%{version}.tar.gz
Source1:        %{forge}/releases/download/v%{version}/%{srcname}-vendor-%{version}.tar.xz
# The offline Places basemap, checked against its pinned SHA-256 in %%prep.
Source2:        https://github.com/narrrl/proton-rs/releases/download/basemap-v1/basemap-v1.pmtiles
%endif
%global basemap_sha256 ce9acab1b7ed7f15b23e2365b1b6a580db79f4bc4421851ee673eff4c920d280

# Libraries by their pkg-config names, which Fedora and openSUSE both provide
# under their own package names.
BuildRequires:  cargo
BuildRequires:  rust >= 1.99
BuildRequires:  pkgconfig
BuildRequires:  pkgconfig(fuse3)
BuildRequires:  pkgconfig(gtk4)
BuildRequires:  pkgconfig(libadwaita-1)
BuildRequires:  pkgconfig(libsecret-1)
BuildRequires:  pkgconfig(dbus-1)
BuildRequires:  pkgconfig(glib-2.0)
BuildRequires:  pkgconfig(webkitgtk-6.0)
BuildRequires:  gettext

# rpmbuild also requires each library by the soname it finds in the binaries.
# openSUSE names its library packages by soname, so only the programs are
# named there; Fedora's names stay as they were.
Requires:       polkit
Requires:       fuse3
Requires:       xdg-utils
%if 0%{?suse_version}
Requires:       exiftool
%else
Requires:       gtk4
Requires:       libadwaita
Requires:       libsecret
Requires:       webkitgtk6.0
Requires:       perl-Image-ExifTool
%endif

# DE-specific; do not Require a single desktop environment. dnf installs weak
# dependencies by default, so each is conditional on its own desktop: a plain
# `Recommends: kwallet` pulled KDE Frameworks onto GNOME installs.
%if 0%{?suse_version}
Recommends:     (gnome-keyring or plasma6-workspace)
Recommends:     iso-codes
Recommends:     (gnome-shell-extension-appindicator if gnome-shell)
Recommends:     (kwalletd6 if plasma6-workspace)
%else
Recommends:     (gnome-keyring or plasma-workspace)
Recommends:     iso-codes
Recommends:     (gnome-shell-extension-appindicator if gnome-shell)
Recommends:     (kwallet if plasma-workspace)
%endif

# Only for `pdfs-prompt --fzf`; every other front end works without them.
Suggests:       fzf
Suggests:       foot

Provides:       pdfs = %{version}-%{release}
%if 0%{?axion}
Conflicts:      proton-drive-linux
%endif

%description
%if 0%{?axion}
The Axion build of proton-drive-linux, for Axion, a self-hosted server that
speaks the Proton Drive API: a FUSE virtual mount with block-level caching, a
scriptable CLI, and a GTK4/Libadwaita desktop app with system tray and search
launcher. Not affiliated with Proton AG; for Proton Drive, install
proton-drive-linux instead.
%else
Files-on-demand Proton Drive for the Linux desktop: a FUSE virtual mount with
block-level caching, a scriptable CLI, and a GTK4/Libadwaita desktop app with
system tray and search launcher. Unofficial and not affiliated with Proton AG.
%endif

%prep
%if 0%{?git_dir:1}
# In-tree build: no Source tarball.
test -f %{git_dir}/Cargo.toml
cp -a %{git_dir}/LICENSE .
%else
# -a 1 unpacks the vendored crates and their source mappings.
%autosetup -n %{srcname}-%{version} -a 1
echo "%{basemap_sha256}  %{SOURCE2}" | sha256sum --check --quiet
# Older vendor tarballs contained only crates.io dependencies.
if [ ! -f .cargo/config.toml ]; then
  mkdir -p .cargo
  cat > .cargo/config.toml <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF
fi
%endif

%build
# The release workflow has already built target/release and passes --define "prebuilt 1".
# rpmbuild exports its own compiler flags, which would make cargo rebuild everything.
%if 0%{?prebuilt}
test -x %{git_dir}/target/release/pdfs
%else
cd %{src}
cargo build --release %{?git_dir:--locked}%{!?git_dir:--frozen} \
  %{?axion:--features pdfs-cli/axion,pdfs-gui/axion} \
  --bin pdfs \
  --bin pdfs-tray \
  --bin pdfs-app \
  --bin pdfs-prompt
%endif

%install
rel=%{src}/target/release
install -D -m0755 "$rel/pdfs"        %{buildroot}%{_bindir}/pdfs
install -D -m0755 "$rel/pdfs-tray"   %{buildroot}%{_bindir}/pdfs-tray
install -D -m0755 "$rel/pdfs-app"    %{buildroot}%{_bindir}/pdfs-app
install -D -m0755 "$rel/pdfs-prompt" %{buildroot}%{_bindir}/pdfs-prompt

install -D -m0644 %{src}/packaging/io.narl.proton-drive-linux.desktop \
  %{buildroot}%{_datadir}/applications/io.narl.proton-drive-linux.desktop
install -D -m0644 %{src}/packaging/io.narl.proton-drive-linux-docs.desktop \
  %{buildroot}%{_datadir}/applications/io.narl.proton-drive-linux-docs.desktop
install -D -m0644 %{src}/packaging/io.narl.proton-drive-linux.mime.xml \
  %{buildroot}%{_datadir}/mime/packages/io.narl.proton-drive-linux.xml
install -D -m0644 %{src}/packaging/io.narl.proton-drive-linux-tray.desktop \
  %{buildroot}%{_sysconfdir}/xdg/autostart/io.narl.proton-drive-linux-tray.desktop
install -D -m0644 %{src}/packaging/io.narl.proton-drive-linux.svg \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.narl.proton-drive-linux.svg
install -D -m0644 -t %{buildroot}%{_datadir}/icons/hicolor/scalable/status \
  %{src}/crates/pdfs-gui/resources/icons/tray/*.svg
install -D -m0644 %{src}/packaging/io.narl.proton-drive-linux.policy \
  %{buildroot}/usr/share/polkit-1/actions/io.narl.proton-drive-linux.policy
install -D -m0644 %{src}/packaging/proton-drive.service \
  %{buildroot}/usr/lib/systemd/user/proton-drive.service
%if 0%{?git_dir:1}
# scripts/fetch-basemap.sh puts it here for in-tree builds.
basemap=%{git_dir}/data/basemap-v1.pmtiles
%else
basemap=%{SOURCE2}
%endif
echo "%{basemap_sha256}  $basemap" | sha256sum --check --quiet
install -D -m0644 "$basemap" %{buildroot}%{_datadir}/proton-drive-linux/basemap-v1.pmtiles
%{src}/po/build.sh %{buildroot}%{_datadir}/locale
%{src}/packaging/completions.sh "$rel/pdfs" %{buildroot}%{_datadir}
%if 0%{!?git_dir:1}
# dnf brings new releases from COPR, so the app does not offer its own check.
install -D -m0644 /dev/null %{buildroot}%{_datadir}/proton-drive-linux/managed-updates
%endif

# Removing the package does not stop a running daemon: it keeps serving the
# mount from the deleted binary, so files deleted under the mount afterwards,
# `rm -rf ~/ProtonDrive` included, are still deleted on Proton Drive. Stop every
# logged-in user's service first; anything still queued stays on disk for the
# next install. $1 is 0 on an erase and 1 on an upgrade. Same loop as
# packaging/proton-drive.install.
%preun
if [ "$1" -eq 0 ]; then
  for dir in /run/user/*; do
    user=$(id -nu "${dir##*/}" 2>/dev/null) || continue
    if runuser -u "$user" -- env XDG_RUNTIME_DIR="$dir" \
      systemctl --user --quiet is-active proton-drive.service 2>/dev/null; then
      echo "Stopping Proton Drive for $user, which unmounts its drive."
      runuser -u "$user" -- env XDG_RUNTIME_DIR="$dir" \
        systemctl --user stop proton-drive.service 2>/dev/null || :
    fi
  done
fi

%files
%license LICENSE
%{_bindir}/pdfs
%{_bindir}/pdfs-tray
%{_bindir}/pdfs-app
%{_bindir}/pdfs-prompt
%{_datadir}/applications/io.narl.proton-drive-linux.desktop
%{_datadir}/applications/io.narl.proton-drive-linux-docs.desktop
%{_datadir}/mime/packages/io.narl.proton-drive-linux.xml
%{_sysconfdir}/xdg/autostart/io.narl.proton-drive-linux-tray.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.narl.proton-drive-linux.svg
%{_datadir}/icons/hicolor/scalable/status/io.narl.proton-drive-linux-tray-*.svg
/usr/lib/systemd/user/proton-drive.service
%{_datadir}/polkit-1/actions/io.narl.proton-drive-linux.policy
%{_datadir}/locale/*/LC_MESSAGES/pdfs.mo
%{_datadir}/bash-completion/completions/pdfs
%{_datadir}/zsh/site-functions/_pdfs
%{_datadir}/fish/vendor_completions.d/pdfs.fish
%dir %{_datadir}/proton-drive-linux
%{_datadir}/proton-drive-linux/basemap-v1.pmtiles
%if 0%{!?git_dir:1}
%{_datadir}/proton-drive-linux/managed-updates
%endif

%changelog
* Sun Jul 19 2026 Local Packager - 0.4.0-1
- Initial Fedora local package (in-tree cargo build).

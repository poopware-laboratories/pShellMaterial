# Built by packaging/build-rpm.sh, which compiles the program first: it is one static file.
Name:           pshellmaterial
Version:        %{version_}
Release:        1
Summary:        Android-style Material 3 shell for Linux phones and tablets
License:        AGPL-3.0-or-later AND GPL-3.0-only AND Apache-2.0 AND CC0-1.0 AND MIT AND BSD-2-Clause AND BSD-3-Clause AND Zlib AND Unicode-3.0 AND MPL-2.0 AND HPND-sell-variant AND LicenseRef-Fedora-Public-Domain
URL:            https://github.com/poopware-laboratories/pShellMaterial
Requires:       hicolor-icon-theme
Requires:       dbus-daemon
Requires:       (rsms-inter-fonts or google-noto-sans-fonts or dejavu-sans-fonts)
Recommends:     poopterm
Recommends:     NetworkManager
Recommends:     google-noto-color-emoji-fonts
Recommends:     pulseaudio-utils
Recommends:     ModemManager
Recommends:     greetd
Recommends:     fprintd
Recommends:     qt6ct
Suggests:       waydroid
Suggests:       mpv

%global debug_package %{nil}
%global __strip /bin/true

%description
Home screen, app drawer, quick settings, recent apps, lock screen, on-screen
keyboard, phone, messages and other apps of its own, for touchscreens. It
draws without a GPU, and gives GTK and Qt apps the same colours.

%install
cd %{here}
DESTDIR=%{buildroot} PREFIX=%{_prefix} SYSCONFDIR=%{_sysconfdir} PAM=system-auth LICENCES=share/licenses/%{name} packaging/install.sh

%files
%license %{_licensedir}/%{name}
%{_bindir}/%{name}
%{_bindir}/%{name}-session
%{_datadir}/%{name}
%{_datadir}/wayland-sessions/%{name}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{name}.svg
%{_datadir}/doc/%{name}
%{_prefix}/lib/udev/rules.d/90-%{name}.rules
%config(noreplace) %{_sysconfdir}/pam.d/%{name}

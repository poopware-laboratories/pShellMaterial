Name:           pshellmaterial
Version:        26.12.0
Release:        1
Summary:        Android-style Material 3 shell for Linux phones and tablets
License:        AGPL-3.0-or-later AND Apache-2.0
URL:            https://github.com/poopware-laboratories/pShellMaterial
Source0:        %{name}-%{version}.tar.gz
BuildArch:      noarch
Requires:       python3 >= 3.11
Requires:       hicolor-icon-theme
Requires:       python3-pyside6
Requires:       python3-dbus
Requires:       python3-gobject-base
Requires:       dbus-daemon
Requires:       qt6-qtdeclarative
Requires:       qt6-qtwayland
Requires:       qt6-qtvirtualkeyboard
Requires:       qt6-qtsvg
Recommends:     NetworkManager
Recommends:     ModemManager
Recommends:     greetd
Recommends:     fprintd
Recommends:     qt6ct
Suggests:       waydroid

%global __brp_python_bytecompile %{nil}
%global debug_package %{nil}

%description
Home screen, app drawer, quick settings, recents, lock screen, on-screen
keyboard, phone and messages, settings and a desktop layout for larger
screens. Themes GTK and Qt apps with the same colours.

%prep
%autosetup

%install
DESTDIR=%{buildroot} PREFIX=%{_prefix} SYSCONFDIR=%{_sysconfdir} PAM=system-auth packaging/install.sh

%post
python3 -m compileall -q %{_datadir}/%{name}/%{name} || :

%preun
[ "$1" -gt 0 ] || find %{_datadir}/%{name} -name __pycache__ -type d -prune -exec rm -rf {} + || :

%files
%license LICENSE
%{_bindir}/%{name}
%{_bindir}/%{name}-session
%{_datadir}/%{name}
%{_datadir}/wayland-sessions/%{name}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{name}.svg
%{_datadir}/doc/%{name}
%config(noreplace) %{_sysconfdir}/pam.d/%{name}

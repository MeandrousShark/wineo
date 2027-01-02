# SPDX-License-Identifier: 0BSD
# Packaging written with AI assistance and reviewed by the maintainer.
#
# One spec for Fedora (COPR) and openSUSE (OBS). Only the runtime library
# names differ between them, and they sit under the suse_version test below.

# The release profile strips the binaries, so there is nothing for a
# debuginfo package to hold, and rpm would fail on the empty one.
%global debug_package %{nil}

Name:           wineo
Version:        1.16.2
Release:        1%{?dist}
Summary:        Launcher for Wine and Proton programs, native games, Steam, and GOG
# The crates compiled into the binaries, from `cargo deny list`, with each
# "OR" resolved to a choice. 0BSD is the patched hexf-parse in third_party/,
# and OFL-1.1 is the Noto Sans fonts embedded in wineo-gui. The patched
# cosmic-text in third_party/ is MIT or Apache-2.0, already listed.
License:        GPL-3.0-or-later AND 0BSD AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND ISC AND MIT AND OFL-1.1 AND Unicode-3.0 AND Unlicense AND Zlib
URL:            https://github.com/MeandrousShark/wineo
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendored.tar.xz
Packager:       Michael Hannon <accounts@hannoncloud.com>
ExclusiveArch:  x86_64

# The vendored tarball carries every crate, so a build needs no network.
BuildRequires:  cargo >= 1.90
BuildRequires:  rust >= 1.90
BuildRequires:  gcc
BuildRequires:  pkgconfig
BuildRequires:  pkgconfig(liblzma)
BuildRequires:  pkgconfig(libudev)
# OBS fails a package with directories nothing owns, and this owns the icons'.
%if 0%{?suse_version}
BuildRequires:  hicolor-icon-theme
%endif

# wineo-gui loads everything but libudev with dlopen, so rpm can't find
# these libraries. The names are the README's Fedora list, and openSUSE's
# library packages carry the soname in their names. The last entry in each
# branch is the system certificate store that HTTPS requests read; openSUSE
# ships the roots in ca-certificates-mozilla.
Requires:       hicolor-icon-theme
%if 0%{?suse_version}
Requires:       libX11-6
Requires:       libX11-xcb1
Requires:       libxcb1
Requires:       libxkbcommon0
Requires:       libxkbcommon-x11-0
Requires:       libXcursor1
Requires:       libXi6
Requires:       libwayland-client0
Requires:       libwayland-egl1
Requires:       libglvnd
Requires:       libvulkan1
Requires:       libudev1
Requires:       ca-certificates-mozilla
%else
Requires:       libX11
Requires:       libX11-xcb
Requires:       libxcb
Requires:       libxkbcommon
Requires:       libxkbcommon-x11
Requires:       libXcursor
Requires:       libXi
Requires:       libwayland-client
Requires:       libwayland-egl
Requires:       libglvnd-egl
Requires:       vulkan-loader
Requires:       systemd-libs
Requires:       ca-certificates
%endif
Recommends:     wine
Recommends:     winetricks
# openSUSE's repositories don't have umu-launcher.
%if !0%{?suse_version}
Recommends:     umu-launcher
%endif

%description
A launcher and library for Linux, written in Rust, for Windows programs and
games run with Wine or Proton, native Linux games, your Steam library, and
the GOG games you own. Each one gets its own named environment. For Windows
software that's a prefix, a runner (Wine or Proton through umu), launch
targets, and settings, all in plain TOML you can read and edit. Use it from
the command line or the desktop app.

%prep
%autosetup -n %{name}-%{version}

%build
# Inside the tree so nothing touches the build user's home.
export CARGO_HOME="$PWD/.cargo-home"
# Fat LTO with one codegen unit ran past COPR's 5 hour limit on every target.
export CARGO_PROFILE_RELEASE_LTO=thin
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --release --frozen %{?_smp_mflags} \
    --package wineo-cli --package wineo-gui

# Package builds don't run the test suite; a tagged release has passed CI.

%install
scripts/stage-install.sh --license-dir %{_datadir}/licenses/%{name} \
    %{buildroot} target/release

%files
%dir %{_datadir}/licenses/%{name}
%license %{_datadir}/licenses/%{name}/LICENSE
%license %{_datadir}/licenses/%{name}/THIRD_PARTY.md
%{_bindir}/wineo
%{_bindir}/wineo-gui
%{_mandir}/man1/wineo*.1*
%{_datadir}/applications/wineo-gui.desktop
%{_datadir}/icons/hicolor/scalable/apps/wineo-gui.svg
%{_datadir}/bash-completion/completions/wineo
%{_datadir}/zsh/site-functions/_wineo
%{_datadir}/fish/vendor_completions.d/wineo.fish
%{_datadir}/doc/%{name}/
# Fedora's filesystem package owns these; openSUSE's build root has no owner.
%if 0%{?suse_version}
%dir %{_datadir}/fish
%dir %{_datadir}/fish/vendor_completions.d
%dir %{_datadir}/zsh
%dir %{_datadir}/zsh/site-functions
%endif

%changelog
* Sat Jan 02 2027 Michael Hannon <accounts@hannoncloud.com> - 1.16.2-1
- Package the 1.16.2 release from the vendored source tarball.

* Fri Jan 01 2027 Michael Hannon <accounts@hannoncloud.com> - 1.16.1-1
- Package the 1.16.1 release from the vendored source tarball.

* Fri Jan 01 2027 Michael Hannon <accounts@hannoncloud.com> - 1.16.0-1
- Package the 1.16.0 release from the vendored source tarball.

* Sun Dec 27 2026 Michael Hannon <accounts@hannoncloud.com> - 1.15.1-1
- Package the 1.15.1 release from the vendored source tarball.

* Sat Dec 26 2026 Michael Hannon <accounts@hannoncloud.com> - 1.15.0-1
- Package the 1.15.0 release from the vendored source tarball.

* Tue Dec 22 2026 Michael Hannon <accounts@hannoncloud.com> - 1.14.0-1
- Package the 1.14.0 release from the vendored source tarball.

* Wed Dec 16 2026 Michael Hannon <mphannon@pm.me> - 1.13.3-1
- Package the 1.13.3 release from the vendored source tarball.

* Wed Dec 16 2026 Michael Hannon <mphannon@pm.me> - 1.13.2-1
- Package the 1.13.2 release from the vendored source tarball.

* Sun Dec 13 2026 Michael Hannon <mphannon@pm.me> - 1.13.1-1
- Package the 1.13.1 release from the vendored source tarball.

* Fri Dec 11 2026 Michael Hannon <mphannon@pm.me> - 1.13.0-1
- Package the 1.13.0 release from the vendored source tarball.

* Tue Dec 08 2026 Michael Hannon <mphannon@pm.me> - 1.12.0-1
- Package the 1.12.0 release from the vendored source tarball.

* Wed Dec 02 2026 Michael Hannon <mphannon@pm.me> - 1.11.0-1
- Package the 1.11.0 release from the vendored source tarball.

* Thu Nov 26 2026 Michael Hannon <mphannon@pm.me> - 1.10.1-1
- Package the 1.10.1 release from the vendored source tarball.

* Tue Nov 24 2026 Michael Hannon <mphannon@pm.me> - 1.10.0-1
- Package the 1.10.0 release from the vendored source tarball.

* Sun Nov 22 2026 Michael Hannon <mphannon@pm.me> - 1.9.0-1
- Package the 1.9.0 release from the vendored source tarball.

* Fri Nov 20 2026 Michael Hannon <mphannon@pm.me> - 1.8.0-1
- Package the 1.8.0 release from the vendored source tarball.

* Thu Nov 19 2026 Michael Hannon <mphannon@pm.me> - 1.7.0-1
- Package the 1.7.0 release from the vendored source tarball.

* Tue Nov 17 2026 Michael Hannon <mphannon@pm.me> - 1.6.1-1
- Package the 1.6.1 release from the vendored source tarball.

* Sun Nov 15 2026 Michael Hannon <mphannon@pm.me> - 1.6.0-1
- Package the 1.6.0 release from the vendored source tarball.

* Fri Nov 13 2026 Michael Hannon <mphannon@pm.me> - 1.5.2-1
- Package the 1.5.2 release from the vendored source tarball.

* Thu Nov 12 2026 Michael Hannon <mphannon@pm.me> - 1.5.1-1
- Package the 1.5.1 release from the vendored source tarball.

* Wed Nov 11 2026 Michael Hannon <mphannon@pm.me> - 1.5.0-1
- Package the 1.5.0 release from the vendored source tarball.

* Sun Nov 08 2026 Michael Hannon <mphannon@pm.me> - 1.4.1-1
- Package the 1.4.1 release from the vendored source tarball.

* Sun Nov 08 2026 Michael Hannon <mphannon@pm.me> - 1.4.0-1
- Package the 1.4.0 release from the vendored source tarball.

* Wed Nov 04 2026 Michael Hannon <mphannon@pm.me> - 1.3.0-1
- Package the 1.3.0 release from the vendored source tarball.

* Mon Nov 02 2026 Michael Hannon <mphannon@pm.me> - 1.2.0-1
- Package the 1.2.0 release from the vendored source tarball.

* Sun Nov 01 2026 Michael Hannon <mphannon@pm.me> - 1.1.2-1
- Package the 1.1.2 release from the vendored source tarball.

* Sat Oct 31 2026 Michael Hannon <mphannon@pm.me> - 1.1.1-1
- Package the 1.1.1 release from the vendored source tarball.

* Sat Oct 31 2026 Michael Hannon <mphannon@pm.me> - 1.1.0-3
- Own the directories that OBS's file list check flagged.

* Sat Oct 31 2026 Michael Hannon <mphannon@pm.me> - 1.1.0-2
- Build with thin LTO so COPR finishes inside its time limit.

* Fri Oct 30 2026 Michael Hannon <mphannon@pm.me> - 1.1.0-1
- Package the 1.1.0 release from the vendored source tarball.

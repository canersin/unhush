# rpmbuild -bb --define "ver 0.1.0" --define "cli DIR" --define "gui DIR" --define "engine DIR" --define "src REPO" unhush.spec
%global debug_package %{nil}
%global __strip /bin/true
%global lib /usr/libexec/unhush
Name:           unhush
Version:        %{ver}
Release:        1
Summary:        Opens blocked sites with one button
License:        GPL-3.0-only AND MIT
URL:            https://github.com/canersin/unhush
Requires:       nftables
Recommends:     polkit
Recommends:     libEGL.so.1()(64bit)
Recommends:     libGL.so.1()(64bit)
Recommends:     libxkbcommon.so.0()(64bit)
Recommends:     libxkbcommon-x11.so.0()(64bit)
Recommends:     libwayland-client.so.0()(64bit)
Recommends:     libXcursor.so.1()(64bit)
Recommends:     libXi.so.6()(64bit)
Recommends:     libXrandr.so.2()(64bit)

%description
Desktop app, command line tool and background service that get around
deep packet inspection. No third-party server is involved. Uses zapret2.

%install
sh %{src}/packaging/linux/stage.sh %{buildroot} %{lib} %{cli} %{gui} %{engine}

%post
if [ $1 -gt 1 ]; then %{lib}/unhush-service refresh || :; fi

%preun
if [ $1 -eq 0 ]; then %{lib}/unhush-service uninstall || :; fi

%files
%license /usr/share/licenses/unhush
%{lib}
/usr/bin/unhush
/usr/bin/unhush-app
/usr/share/applications/unhush.desktop
/usr/share/icons/hicolor/256x256/apps/unhush.png
/usr/share/icons/hicolor/scalable/apps/unhush.svg
%config(noreplace) /etc/xdg/autostart/unhush-tray.desktop

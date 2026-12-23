# make && sudo make install        needs Rust; the engine is downloaded and verified
PREFIX ?= /usr/local
ARCH := $(patsubst aarch64,arm64,$(shell uname -m))
CARGO ?= cargo

all:
	$(CARGO) build --locked --release -p unhush -p unhush-service -p unhush-app
	[ -d target/engine ] || sh packaging/fetch-engine.sh linux-$(ARCH) target/engine

# Nothing is registered here: open the app or run "unhush setup" afterwards
install:
	rm -rf target/stage
	sh packaging/linux/stage.sh target/stage $(PREFIX)/lib/unhush target/release target/release target/engine
	mkdir -p "$(DESTDIR)$(PREFIX)/lib" "$(DESTDIR)$(PREFIX)/bin" "$(DESTDIR)/usr/share" "$(DESTDIR)/etc/xdg/autostart"
	rm -rf "$(DESTDIR)$(PREFIX)/lib/unhush"
	cp -R target/stage$(PREFIX)/lib/unhush "$(DESTDIR)$(PREFIX)/lib/"
	cp -P target/stage/usr/bin/unhush target/stage/usr/bin/unhush-app "$(DESTDIR)$(PREFIX)/bin/"
	cp -R target/stage/usr/share/. "$(DESTDIR)/usr/share/"
	cp target/stage/etc/xdg/autostart/unhush-tray.desktop "$(DESTDIR)/etc/xdg/autostart/"

uninstall:
	[ ! -x "$(DESTDIR)$(PREFIX)/lib/unhush/unhush-service" ] || [ -n "$(DESTDIR)" ] || "$(PREFIX)/lib/unhush/unhush-service" uninstall
	rm -rf "$(DESTDIR)$(PREFIX)/lib/unhush" "$(DESTDIR)/usr/share/licenses/unhush"
	rm -f "$(DESTDIR)$(PREFIX)/bin/unhush" "$(DESTDIR)$(PREFIX)/bin/unhush-app" "$(DESTDIR)/usr/share/applications/unhush.desktop" "$(DESTDIR)/etc/xdg/autostart/unhush-tray.desktop" \
		"$(DESTDIR)/usr/share/icons/hicolor/256x256/apps/unhush.png" "$(DESTDIR)/usr/share/icons/hicolor/scalable/apps/unhush.svg"

.PHONY: all install uninstall

<img src="desktop/assets/icon.svg" width="72" alt="">

# Unhush

İnternet sağlayıcının engellediği siteleri açar. Tek düğme; terminal, hesap ya da VPN sunucusu gerekmez.

[English](README.md)

Birçok sağlayıcı, bağlantının ilk paketindeki site adını okuyarak engel koyar. Unhush o paketi filtrenin okuyamayacağı biçime sokar; trafiğin yine doğrudan siteye gider. Her sağlayıcı farklı olduğu için Unhush birçok yöntemi senin hattında dener ve işe yarayanı kullanır. Alttaki motor [zapret2](https://github.com/bol-van/zapret2)'dir.

## Neler yapar

- **Sana uygun yöntemi bulur.** Seçtiğin sitelerle dener, kazananı üç kez doğrular.
- **Uyum sağlar.** Yeni bir ağda siteler açılmazsa kendisi yeniden arar ve sonucu o sağlayıcı için hatırlar.
- **Şifreli DNS** kullanır; sağlayıcı yanlış adres veremez.
- Sen istemedikçe **yalnızca listendeki sitelere** dokunur.
- **Arkasını toplar.** Durunca, hatta çökünce bile ağ ayarlarını geri alır. Yeni bir ayar interneti keserse 15 saniye içinde eskisine döner.
- Bize senin hakkında veri göndermez. Bkz. [Gizlilik](#gizlilik).

Sitenin IP adresi tamamen kapalıysa bir şey yapamaz; onu ancak VPN aşar ve Unhush bunu sana söyler. IP adresini gizlemez, seni anonim yapmaz.

## Kurulum

| Sistem | Dosya | Not |
|---|---|---|
| Windows 10/11, x64 | `unhush-setup.exe` | Henüz imzalı değil, SmartScreen uyarabilir |
| macOS 11+ | `unhush-macos.dmg` | İlk açılışta Sistem Ayarları > Gizlilik ve Güvenlik'ten izin ver |
| Debian, Ubuntu, Mint | `unhush_*.deb` | |
| Fedora, openSUSE | `unhush-*.rpm` | |
| Öteki Linux'lar | `unhush-linux-*.tar.gz` | `sudo ./install.sh` |
| Android 8+ | `unhush-android.apk` | Root gerekmez; root modu isteğe bağlı |

Linux'ta ilk açılışta uygulama arka plan servisini kurmak için izin ister (ya da `unhush setup` çalıştır). **Gelişmiş > Sistem kontrolü** neyin eksik olduğunu gösterir. `unhush setup --remove` her şeyi geri alır.

systemd, OpenRC, runit, s6, dinit ve sysvinit; nftables ya da iptables ile çalışır. Hazır masaüstü uygulaması glibc 2.35 ya da yenisini ister (Ubuntu 22.04, Debian 12); servis ve komut satırı aracı musl dahil her dağıtımda çalışır. Arch, Alpine, Void ve Gentoo için paket tarifleri `packaging/linux` içinde. Salt okunur sistemler ve NixOS henüz desteklenmiyor.

Android'de iki mod var. Normal mod Android'in yerel VPN özelliğini kullanır; root istemez, hiçbir VPN sunucusuna bağlanmaz. Root modu Linux'takiyle aynı motoru kullanır ve VPN yerini boş bırakır.

macOS'ta motor yerel bir proxy'dir: yalnızca sistemin proxy ayarına uyan uygulamalar kapsanır, Discord sesi kapsanmaz.

## Sunucular ve betikler

```sh
sudo ./install.sh --cli
unhush tui               # hepsi tek ekranda, ok tuşlarıyla
unhush find              # uygun yöntemi bulur ve açar
unhush add youtube example.com
unhush set boot on       # makineyle birlikte başlar
unhush status --json
unhush help
```

`unhush test` yalnızca bütün siteler açılıyorsa 0 ile çıkar.

## Sorun bildirme

**Gelişmiş > Sorun bildir**'i kullan, `unhush tui` içinde `g`'ye bas ya da `unhush report --github` çalıştır. Raporla dolu bir GitHub sayfası açılır; önce okursun, sen göndermeden hiçbir şey gitmez. Raporda IP adresin, site listen ve kullanıcı adın yoktur.

## Gizlilik

Unhush şu servislerle, yalnızca kendi işi için konuşur:

- Şifreli DNS ve internet kontrolü için Cloudflare (1.1.1.1), olmazsa Google (8.8.8.8)
- Dış IP adresini öğrenmek için Cloudflare; ilk üç bölümünden sağlayıcı adını bulmak için Team Cymru'nun açık DNS kayıtları
- Açılıp açılmadığını görmek için listendeki siteler

"Ağ değişince uyum sağla" kapalıyken sağlayıcı yalnızca `unhush doctor` çalıştırınca sorulur.

## Derleme

```sh
cargo build --release
sh packaging/fetch-engine.sh linux-x86_64 target/release/engine
sudo target/release/unhush-service run --allow-uid $(id -u)
target/release/unhush-app
```

`core` ortak mantığı, `service` yetkili arka plan servisini, `cli` komut satırı aracını, `desktop` uygulamayı içerir. Servis yalnızca belirli komutları kabul eder, gelen metni hiçbir zaman çalıştırmaz.

## Lisans

GPL-3.0-only. İçindeki öteki parçalar [THIRD-PARTY.md](THIRD-PARTY.md) dosyasında. Kullanmadan önce bulunduğun yerin yasalarına bak.

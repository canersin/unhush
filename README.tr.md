<img src="desktop/assets/icon.svg" width="84" alt="">

# Unhush

[English](README.md) | **Türkçe**

İnternet sağlayıcının engellediği siteleri açar. Tek düğme; hesap yok, VPN sunucusu yok.

Sağlayıcıların çoğu, bağlantının ilk paketindeki site adını okuyarak engeller. Unhush o paketi filtrenin okuyamayacağı hale getirir; trafiğin yine doğrudan siteye, tam hızda gider. Her sağlayıcı farklı olduğu için Unhush kendi hattında birçok yöntemi dener ve çalışanı kullanır.

Linux, Windows, macOS, Android, OpenWrt ve Entware modemler ile FreeBSD'de çalışır. Alttaki motor [zapret2](https://github.com/bol-van/zapret2).

![Unhush'ı açma ve sayfalar arasında gezinme](docs/screenshots/demo.gif)

- [Özellikler](#özellikler)
- [Ekran görüntüleri](#ekran-görüntüleri)
- [Hangi dosyayı indireyim?](#hangi-dosyayı-indireyim)
- [Kurulum](#kurulum)
- [İlk açılış](#ilk-açılış)
- [Terminalde](#terminalde)
- [Ayarlar](#ayarlar)
- [Nasıl çalışır](#nasıl-çalışır)
- [Yapamadıkları](#yapamadıkları)
- [Dosyalar ve klasörler](#dosyalar-ve-klasörler)
- [Sorun çözme](#sorun-çözme)
- [Sorun bildirme](#sorun-bildirme)
- [Gizlilik](#gizlilik)
- [Kaldırma](#kaldırma)
- [Kaynaktan derleme](#kaynaktan-derleme)
- [Lisans](#lisans)

## Özellikler

- **Sana uygun olanı bulur.** Yöntemleri seçtiğin sitelerle dener, kazananı üç kez sınar.
- **Uyum sağlar.** Yeni bir ağda siteler açılmazsa kendiliğinden yeniden arar ve sonucu o sağlayıcı için hatırlar.
- **Şifreli DNS**, sağlayıcı yanlış adres veremesin diye. dnscrypt-proxy gibi yerel bir DNS programı durursa yerine Unhush yanıtlar.
- **"Neden açılmıyor?"** Bütün kontrolleri yapar, tek bir yanıt verir ve mümkünse tek düğmeyle düzeltir.
- **Uygulama içinden güncelleme:** Windows ve Android'de. İndirilen dosya kurulmadan önce GitHub'daki özetiyle karşılaştırılır.
- **Çalışan ayarı paylaşma:** kod ya da dosya olarak, bilgisayarlar ve telefonlar arasında.
- **Whitelist ya da blacklist.** Başta yalnız listendeki sitelere dokunur. Discord, Roblox, YouTube, Instagram, X, Reddit, Wikipedia ve başkaları için hazır gruplar var.
- **Uygulama seçme.** Bütün uygulamalara, yalnız seçtiklerine ya da seçtiklerin dışındakilere uygulanır. systemd ve nftables kullanan Linux'larda, Windows'ta ve Android'de.
- **Discord sesli sohbet**: Linux, Windows, FreeBSD ve root'lu Android'de.
- **Arkasını toplar.** Durunca, hatta çökünce bile ağ ayarları eski haline döner. Yeni ayar interneti keserse 15 saniye içinde öncekine geçer.
- **Üç kullanım yolu:** masaüstü uygulaması, kısayollu ve fareli tam ekran terminal arayüzü, betiklere uygun komut satırı. Üçü aynı ayarları kullanır.
- **Topluluk listeleri:** resmî listelere ve topluluk listelerine uygulamanın içinden ya da [siteden](https://unhush.netlify.app) bak, istediğin kadarını seç, tek dokunuşla whitelist'e ya da blacklist'e ekle, kendi listeni gönder ya da arkadaşına bağlantıyla ver. Listeler seninkinin yerine geçmez, ona eklenir; birini kaldırınca öteki listelerinle ortak siteler kalır. Açılmayan ya da bozulan siteyi tek düğmeyle bildir.
- **24 renk teması**, ya da duvar kâğıdının veya sistemin rengi. Türkçe ve İngilizce.
- **Hafif.** Arka planda küçük bir Rust servisi var, içinde tarayıcı yok.

## Ekran görüntüleri

| | |
|---|---|
| ![Ana sayfa](docs/screenshots/home.png) | ![Yöntemler](docs/screenshots/methods.png) |
| ![Siteler](docs/screenshots/sites.png) | ![Temalar](docs/screenshots/appearance.png) |

`unhush tui`:

![Terminal arayüzü](docs/screenshots/tui.png)

## Hangi dosyayı indireyim?

Hepsi [sürümler sayfasında](https://github.com/canersin/unhush/releases/latest).

| Sistem | Dosya |
|---|---|
| Windows 10/11, 64 bit | `unhush-setup.exe` |
| macOS 11+ | `unhush-macos.dmg` |
| Android 8+ | `unhush-android.apk` ya da [F-Droid depomuz](https://canersin.github.io/unhush/) |
| Debian, Ubuntu, Mint, Pop!_OS | `unhush_<sürüm>_amd64.deb` ya da `_arm64.deb` |
| Fedora, openSUSE, Nobara | `unhush-<sürüm>-1.x86_64.rpm` ya da `.aarch64.rpm` |
| Arch ve türevleri | AUR: `unhush-bin` ya da `unhush-git` |
| NixOS | bu depodaki flake |
| Alpine, Gentoo, Void | [`packaging/linux`](packaging/linux) içindeki tarifler |
| postmarketOS, Alpine ve musl kullanan diğer sistemler | `unhush-linux-musl-<mimari>.tar.gz` |
| Diğer Linux'lar, sunucular | `unhush-linux-<mimari>.tar.gz` |
| OpenWrt, Keenetic, Asus ve Entware'li diğer modemler | `unhush-router-<mimari>.tar.gz` |
| FreeBSD 14 ve 15 | `unhush-freebsd-x86_64.tar.gz` |

Aynı sayfadaki `SHA256SUMS.txt` ile indirdiğini denetleyebilirsin: `sha256sum -c SHA256SUMS.txt --ignore-missing`.

Şimdiye kadar denenenler:

| | Denendi | Henüz denenmedi |
|---|---|---|
| Uygulama seçme | Debian 12, emülatörde Android'in VPN modu | gerçek Windows, root'lu telefon |
| Linux | systemd, OpenRC, runit, s6, dinit ve sysvinit; nftables ve iptables | Nix ile derleme |
| Android | root ile ve VPN modunda, ikisi de engelli hatta | |
| OpenWrt | 25.12, x86, sanal makinede | gerçek modemler, ARM |
| Entware | x86 sürümü, kendi iptables'ıyla | gerçek Keenetic ve Asus modemler |
| FreeBSD | 15.2, x86, sanal makinede | 14, başka cihazlara ağ geçidi olarak |

Gerçek cihazlardan gelen sonuçlar çok işe yarar, bkz. [Sorun bildirme](#sorun-bildirme).

## Kurulum

### Windows

`unhush-setup.exe`'yi çalıştır. Henüz kod imzası yok, SmartScreen uyarabilir: **Ek bilgi > Yine de çalıştır**. Bazı antivirüsler, motorun paketleri görmesini sağlayan WinDivert sürücüsünü işaretleyebilir.

### macOS

`.dmg`'yi aç, Unhush'ı Uygulamalar'a sürükle. İlk açılışta **Sistem Ayarları > Gizlilik ve Güvenlik**'ten izin ver. Burada motor yerel bir vekil sunucudur; yalnız sistemin vekil ayarına uyan programlarda çalışır. Unhush macOS'ta Discord sesine dokunmaz: sağlayıcın sesi engellemiyorsa ses çalışır, engelliyorsa Unhush açamaz.

### Android

`.apk`'yı kur ya da [F-Droid depomuzu](https://canersin.github.io/unhush/) F-Droid uygulamasına ekle, güncellemeler oradan gelsin. İkisi ayrı uygulama sayılır, yalnız birini kullan.

Unhush'ın iki modu var:

- **Root'suz** mod Android'in yerel VPN yerini kullanır. Hiçbir VPN sunucusuna bir şey gitmez; "VPN" kendi telefonunda biter.
- **Root'lu** mod Linux'takiyle aynı motoru kullanır ve VPN yerini boş bırakır. Unhush bunu ancak root izni verilince sunar.

### Debian, Ubuntu, Linux Mint, Pop!_OS

```sh
sudo apt install ./unhush_<sürüm>_amd64.deb
```

### Fedora, openSUSE, Nobara

```sh
sudo dnf install ./unhush-<sürüm>-1.x86_64.rpm
```

openSUSE'de: `sudo zypper install --allow-unsigned-rpm ./unhush-<sürüm>-1.x86_64.rpm`.

### Arch Linux ve türevleri (AUR)

```sh
yay -S unhush-bin    # hazır derlenmiş
yay -S unhush-git    # son kaynaktan derlenir
unhush setup         # servisi başlatır, kullanıcına izin verir
```

Motor, AUR'daki `zapret2` ya da `zapret2-bin` paketinden gelir. Onun kendi `zapret2.service` servisini aynı anda açma.

### NixOS

Flake'i ekle, servisi aç. `users` içindekiler root olmadan kullanabilir; her birinin sabit bir `uid`'si olmalı.

```nix
{
  inputs.unhush.url = "github:canersin/unhush";

  outputs = { nixpkgs, unhush, ... }: {
    nixosConfigurations.makinem = nixpkgs.lib.nixosSystem {
      modules = [
        unhush.nixosModules.default
        { services.unhush = { enable = true; users = [ "ben" ]; }; }
      ];
    };
  };
}
```

### Alpine, Gentoo, Void

Dağıtımının tarifini `packaging/linux`'tan kendi overlay'ine ya da `void-packages` ağacına kopyala, her zamanki gibi derle (`abuild -r`, `emerge`, `./xbps-src pkg unhush`).

### Diğer Linux'lar ve sunucular

```sh
tar xzf unhush-linux-x86_64.tar.gz
cd unhush-linux-x86_64
sudo ./install.sh          # masaüstü uygulaması olmadan: sudo ./install.sh --cli
```

Kurulum systemd, OpenRC, runit, s6, dinit ve sysvinit ile, nftables ya da iptables üzerinde çalışır. Bu dosyadaki masaüstü uygulaması glibc 2.35 ve üstünü ister (Ubuntu 22.04, Debian 12); musl'lı dağıtımlarda `unhush-linux-musl` dosyasını al. Servis ve komut satırı her yerde çalışır.

### Linux telefonlar

Masaüstü uygulaması telefon ekranına sığar ve ekran klavyesiyle çalışır. Telefonların çoğu `arm64`'tür: Mobian'da `.deb`, postmarketOS'ta `unhush-linux-musl-arm64.tar.gz` dosyasını al. Telefonun çekirdeğinde NFQUEUE desteği olmalı; var mı, `unhush doctor` söyler.

Flatpak, Snap ve AppImage yok: Unhush root yetkili bir servis ve güvenlik duvarı kuralları ister, bu biçimler bunu sağlayamaz.

### OpenWrt

Modeme kurunca evdeki bütün cihazlar yararlanır: telefonlar, televizyonlar, konsollar. İşlemcine uygun dosyayı seç (`uname -m` gösterir: `aarch64` için `arm64`, `armv7l` için `armv7`). Yaklaşık 5 MB boş yer ister. MIPS modemler henüz desteklenmiyor.

```sh
scp -O unhush-router-arm64.tar.gz root@192.168.1.1:/tmp/
ssh root@192.168.1.1
cd /tmp && tar xzf unhush-router-arm64.tar.gz && cd unhush-router-arm64
sh ./install.sh
unhush find              # çalışanı bulur ve açar
unhush set boot on       # modemle birlikte başlar
```

Kurulum, gereken tek çekirdek modülünü (`kmod-nft-queue`) kendisi ekler. Bilmen gerekenler:

- Siteler modemde açılıp cihazlarında açılmıyorsa **flow offloading**'i kapat (Network > Firewall). Açıksa `unhush doctor` söyler.
- Şifreli DNS, DNS sunucusu olarak modemi kullanan cihazlarda geçerlidir; varsayılan da budur.
- Modemin yazılımını güncellersen ayarların kalır ama program silinir. Kurulumu bir kez daha çalıştır.

### Entware (Keenetic, Asus ve diğerleri)

USB bellekte Entware kurulu olmalı. Keenetic'te ayrıca **Netfilter altsistemi çekirdek modülleri** bileşenini kur. Adımlar OpenWrt'dekiyle aynı. Program bellekteki `/opt/unhush` klasöründe durur ve Entware ile başlar. Modem güvenlik duvarını yeniden yazarsa Unhush kendi kurallarını 20 saniye içinde geri koyar.

### FreeBSD

```sh
tar xzf unhush-freebsd-x86_64.tar.gz
cd unhush-freebsd-x86_64
sudo sh ./install.sh
unhush tui
```

Gerekince `ipfw` ve `ipdivert`'i yükler, yalnız 27 numaralı kural kümesini kullanır. `ipfw` önceden yüklü değilse varsayılanı "izin ver" olacak biçimde yüklenir; başka bir şey değişmez. Şifreli DNS açıkken `/etc/resolv.conf` yerel çözücüyü gösterir. Bu sürüm bilgisayarın kendisi içindir; `pf` ile birlikte ağ geçidi olarak (pfSense, OPNsense) desteklenmez.

## İlk açılış

1. Unhush'ı aç. Linux'ta arka plan servisini kurmak için bir kez izin ister (ya da `unhush setup`).
2. **Siteler**'den sitelerini seç. Discord ve Roblox zaten var.
3. **Bana uygun ayarı bul**'a bas. Bir iki dakika sürer, bitince kendisi açılır.
4. Hiçbiri olmazsa **Derin ara**'yı dene; çok daha fazla yöntem dener.

Bir sitede hâlâ engel sayfası çıkıyorsa tarayıcını yeniden aç: yanlış adresi bir süre hatırlar.

## Terminalde

`unhush tui` her şeyi tek ekranda gösterir. Ok tuşlarını, fareyi ya da şunları kullan:

| Tuş | | Tuş | |
|---|---|---|---|
| `p` | aç ya da kapat | `m` | whitelist ya da blacklist |
| `f` / `d` | ara / derin ara | `t` / `T` | sonraki / önceki tema |
| `r` | siteleri dene | `l` | dil |
| `a` | site ekle | `g` | sorun bildir |
| `x`, `Del` | siteyi çıkar | `1`-`4`, `Tab` | panel değiştir |
| `Enter` | seç | `?` / `q` | yardım / çık |

Betikler için aynıları:

```sh
unhush find              # çalışanı bulur ve açar
unhush on                # ya da: off
unhush add youtube example.com
unhush mode except       # listedekiler hariç hepsi
unhush apps add discord  # uygulama seçer, sonra: unhush apps only | except | all
unhush why               # siteler neden açılmıyor, bul ve düzelt
unhush export            # ayarını koda çevirir; verilen kodu kullanmak için: unhush import KOD
unhush update            # yeni sürüm var mı
unhush test              # yalnız bütün siteler açılırsa 0 ile çıkar
unhush status --json
unhush doctor            # ne eksik, ne çakışabilir
unhush help
```

## PS5, Xbox ve TV

İki yol var:

- **Bilgisayar üzerinden:** Ayarlar > Konsol ve TV'yi aç (terminalde `unhush console on`). Çıkan adresi ve portu cihazın proxy ayarına yaz. PS5'te: Ayarlar > Ağ > Ayarlar > İnternet Bağlantısı Kur, ağının üstünde Options, Gelişmiş Ayarlar, Proxy Sunucusu. Bilgisayar açık kalmalı. Oyunların içi ve sesli sohbet çoğunlukla proxy kullanmaz.
- **Modem üzerinden:** Unhush'u [modeme](#openwrt) kur. Konsolda ayar gerekmez, bütün bağlantılar kapsanır.

Paylaşım yalnız ev ağından gelen bağlantıları kabul eder ve yalnız internetteki adreslere bağlanır; bilgisayarına ya da evdeki başka bir cihaza ulaşılamaz. Aynı ağdaki herkes kullanabilir: ortak ağlarda kapat. Windows'ta güvenlik duvarı iznini kendisi ekler, kapatınca siler. Linux'ta duvarın açıksa gereken komutu gösterir.

Kırılmış PS5'te bilgisayara gerek kalmadan çalışan bir [payload](packaging/ps5) de var.

Gerçek bir konsolla henüz denenmedi.

## Ayarlar

| Ayar | `unhush set` | Varsayılan | |
|---|---|---|---|
| Bilgisayar açılınca başlat | `boot on` | kapalı | en son çalışan ayarı kullanır |
| Ağ değişince uyum sağla | `adapt off` | açık | yeni ağda siteler açılmazsa yeniden arar |
| Şifreli DNS | `dns off` | açık | HTTPS ile Cloudflare'e, olmazsa Google'a sorar |
| Discord sesli sohbet | `voice off` | açık | |
| TCP ve UDP portları | `tcp-ports 80,443` | `443`, `50000-50100` | |
| Bekleme süresi | `timeout 10` | 5 sn | yavaş hatlarda artır |
| Animasyonlar | uygulamada, **Görünüm** | açık | |

## Nasıl çalışır

Unhush iki parçadır.

**Servis** root olarak çalışır ve işi yapar. Güvenlik duvarı, seçilen portlardaki her bağlantının yalnız ilk paketlerini ona verir; motor onları değiştirir, gerisi normal akar. Hız kaybı bu yüzden olmaz. Servis yalnız izin verdiğin kullanıcılardan belirli komutları kabul eder, gelen hiçbir metni çalıştırmaz.

**Uygulama, terminal arayüzü ve komut satırı** senin kullanıcınla çalışır ve servisle yerel bir soketten konuşur. Onları kapatmak hiçbir şeyi durdurmaz.

| Sistem | Motor | Paketleri nasıl görür |
|---|---|---|
| Linux, modemler, root'lu Android | `nfqws2` | nftables ya da iptables, NFQUEUE |
| Windows | `winws2` | WinDivert |
| FreeBSD | `dvtws2` | ipfw divert |
| macOS | `tpws` | yerel vekil sunucu |
| Root'suz Android | ByeDPI | yerel VPN |

Küçük ikinci bir süreç servisi izler. Servis öldürülürse güvenlik duvarı kurallarını siler ve DNS'i geri alır.

## Yapamadıkları

- Bir sitenin IP adresi engelliyse bu tür hiçbir araç açamaz. Yalnız VPN açar; durum buysa Unhush söyler.
- IP adresini gizlemez, seni anonim yapmaz.
- Açık bir VPN ile çakışır. İkisinden birini kapat.
- Linux'ta uygulama seçme, menüden açılan uygulamalarda çalışır. Terminalden açılanlar terminalin kendisi sayılır. Değişiklik yeni bağlantılara işler.
- Silverblue ve SteamOS gibi salt okunur sistemler henüz desteklenmiyor.

## Dosyalar ve klasörler

| | Linux | Windows | macOS |
|---|---|---|---|
| Senin ayarların | `~/.config/unhush` | `%APPDATA%\unhush` | `~/Library/Application Support/unhush` |
| Servisin hatırladıkları | `/var/lib/unhush` | `%ProgramData%\unhush` | aynı klasör |

İkincisi OpenWrt'de `/etc/unhush`, Entware'de `/opt/etc/unhush`, FreeBSD'de `/var/db/unhush` içindedir.

## Sorun çözme

`unhush doctor` ile ya da uygulamada **Gelişmiş > Sistem kontrolü** ile başla.

- **Hiçbir şey açılmıyor:** aramayı, sonra derin aramayı çalıştır. Sağlayıcı filtresini değiştirince eski yöntem işe yaramaz olabilir.
- **Yalnız bir tarayıcıda açılıyor:** öteki kendi DNS'ini kullanıyor ya da eski adresi hatırlıyor olabilir. Yeniden başlat.
- **Blacklist modunda bir site bozuldu:** o siteyi listeye ekle ya da whitelist moduna dön.
- **Seçilen uygulamaya işlemiyor:** tamamen kapatıp menüden yeniden aç. Windows'ta ad, program dosyasının adı olmalı, örneğin `discord.exe`.
- **Discord açılıyor, ses gelmiyor:** Discord sesli sohbetin açık olduğuna bak. macOS'ta Unhush ses engelini açamaz; ses yalnız sağlayıcı engellemiyorsa çalışır.
- **Başka bir zapret, GoodbyeDPI ya da VPN çalışıyor:** Unhush bulup söyler. Aynı anda birini kullan.
- **Kapattığın başka bir program yeniden başlatınca geri geliyor:** `systemctl stop` yalnız bir sonraki açılışa kadar geçerlidir. Unhush kalıcı kapatan komutu gösterir.
- **Fedora'da servis başlamıyor:** `ausearch -m avc -c unhush-service`, SELinux'un durdurup durdurmadığını gösterir.

## Sorun bildirme

**Gelişmiş > Sorun bildir**'i kullan, `unhush tui` içinde `g`'ye bas ya da `unhush report --github` çalıştır. Raporla dolu bir GitHub sayfası açılır; önce okursun, sen göndermeden hiçbir şey gitmez. Raporda IP adresin, site listen ve kullanıcı adın yoktur.

Sende çalıştıysa onu da yaz: sağlayıcın, cihazın ve bulduğu yöntem işe yarar.

## Gizlilik

Kullanım verisi toplanmaz, hesap yoktur. Unhush şu servislerle, yalnızca kendi işi için konuşur:

- Şifreli DNS ve internet kontrolü için Cloudflare (1.1.1.1), olmazsa Google (8.8.8.8)
- Dış IP adresini öğrenmek için Cloudflare; ilk üç bölümünden sağlayıcı adını bulmak için Team Cymru'nun açık DNS kayıtları
- Yeni sürüm var mı diye günde birkaç kez GitHub (pacman kurulumunda ve düz komut satırında bakılmaz)
- Arama bitince Unhush sonucu göndermek isteyip istemediğini sorabilir. **Gönder**'e basmadıkça hiçbir şey gitmez, **Ayrıntılar** giden metnin aynısını gösterir. İçinde yöntem, sisteminin sürümü, aramanın süresi ve Discord, Roblox gibi hazır sitelerin nasıl kapandığı vardır. Yanına ülken ve sağlayıcının adı kaydedilir. IP adresin, kullanıcı adın ve kendi eklediğin siteler kaydedilmez. `unhush set ask-share off` soruyu kapatır
- Arama başlarken aynı sunucuya, sağlayıcında ve ülkende başkalarında hangi yöntemlerin çalıştığı sorulur; yeni bulunanlar sana güncelleme beklemeden ulaşır. Yalnız motorun adı gider; IP adresin kaydedilmez
- Siteler ve Topluluk sayfaları listeleri ve logolarını aynı sunucudan alır (terminalde yalnız sen isteyince). Kendi listenden hiçbir şey gitmez
- Bir siteyi bildirirsen adı, sorunun türü, uygulama sürümü ve sistemin gider; ülken ve sağlayıcının adı da kaydedilir, IP adresin kaydedilmez
- Topluluğa gönderdiğin liste; yazdığın ad, e-posta ve logoyla, ülken ve sağlayıcının adıyla kaydedilir. Geliştirici onaylayınca görünür, e-postan hiç gösterilmez. Reddedilirse e-posta ve logo silinir. "Bu liste sende çalışıyor mu?" yanıtın ülken ve sağlayıcının adıyla kaydedilir. IP adresin kaydedilmez
- Paylaşılan liste bağlantısında siteler `#` işaretinden sonradır; tarayıcı orayı yollamaz, sunucu siteleri görmez
- Açılıp açılmadığını görmek için listendeki siteler

"Ağ değişince uyum sağla" kapalıyken sağlayıcı yalnızca `unhush doctor` çalıştırınca sorulur.

## Kaldırma

| | |
|---|---|
| Windows | **Ayarlar > Uygulamalar** |
| macOS | `/Applications/Unhush.app/Contents/MacOS/unhush-service uninstall` çalıştır, sonra Uygulamalar'dan sil |
| Debian, Fedora, Arch | paket yöneticin; servisi de kaldırır |
| `install.sh`, modemler, FreeBSD | `sudo ./install.sh --remove` |

Kendi ayarların yukarıdaki klasörde kalır.

## Kaynaktan derleme

Rust 1.95 ve üstü ile bir C derleyicisi gerekir.

```sh
git clone https://github.com/canersin/unhush && cd unhush
make && sudo make install
unhush setup
```

Kurmadan denemek için:

```sh
cargo build --release
sh packaging/fetch-engine.sh linux-x86_64 target/release/engine
sudo target/release/unhush-service run --allow-uid $(id -u)
target/release/unhush-app
```

Öteki hedefler: `packaging/router/build.sh` (OpenWrt, Entware, FreeBSD); Android için `packaging/android/build-native.sh`, sonra `android` içinde `./gradlew assembleGithubRelease`.

| Klasör | |
|---|---|
| `core` | ortak mantık: yöntemler, arama, DNS, ayarlar |
| `service` | yetkili arka plan servisi |
| `cli` | komut satırı ve terminal arayüzü |
| `desktop` | masaüstü uygulaması (egui) |
| `android` | Android uygulaması (Kotlin, Compose) ve `core` köprüsü |
| `palette` | renk temaları |
| `packaging` | kurulum dosyaları ve paket tarifleri |

`cargo test` testleri çalıştırır. `unhush-service check` her yöntemi motorun kendisine denetletir.

## Lisans

GPL-3.0-only. İçindeki parçalar [THIRD-PARTY.md](THIRD-PARTY.md)'de. Kullanmadan önce yaşadığın yerin yasalarına bak.

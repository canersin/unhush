# PS5 payload

For a jailbroken PS5 only. It turns the console into its own proxy, so no computer has to stay on.
Any other PS5 can use a computer ("Console and TV" in the settings) or a router instead.

1. Run the jailbreak and its ELF loader (port 9021), then start Unhush in one of these ways:
   - **Icon on the home screen:** copy the `FAKE10880` folder to `/data/homebrew`. ShadowMountPlus adds the icon by itself.
     Opening the icon closes the game that is open, so do it before you start one.
   - **Payload Manager:** upload `unhush-ps5.elf` and launch it.
   - **From a computer:** `nc -N PS5_ADDRESS 9021 < unhush-ps5.elf`
2. A message says that Unhush is on. The icon also opens its page: an on/off button and a test for sites. The page is at `http://127.0.0.1:10880/`, only on the console itself.
3. Settings > Network > Settings > Set Up Internet Connection, Options on your network, Advanced Settings,
   Proxy Server: address `127.0.0.1`, port `10880`. If the console does not accept it, enter the console's own address.

It has to be started again after every restart. Until then nothing opens while the proxy setting is on: set it back to "Do Not Use". The off button of the page is different: the console keeps its internet, without help for blocked sites.

- Connections are left alone at first. When a provider cuts one, eight methods are tried in turn and the one that works is remembered.
- Names are asked from Quad9 and OpenDNS on ports other than 53, because providers fake the answers on 53.
- Sony's names are asked from the console's own DNS, so a block you set up there (NanoDNS) keeps working. System update addresses (`*.update.playstation.net`) are always refused.
- Only the console itself can use the proxy.
- Games themselves and voice chat mostly ignore a proxy.
- Going online with a jailbroken console can get the account or the console banned.

Build: `PS5_PAYLOAD_SDK=/opt/ps5-payload-sdk packaging/ps5/build.sh`. Needs the [SDK](https://github.com/ps5-payload-dev/sdk), clang, lld and zlib.
The icon is made with [ps5-native-app-boilerplate](https://github.com/drakmor/ps5-native-app-boilerplate) (GPL-3.0-or-later), which the script downloads.
The SDK has to know the console's system version. If it does not, the payload ends at once without any message.

Tried on a PS5 with system 14.23.

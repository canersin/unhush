# Distributed under the terms of the GNU General Public License v3
EAPI=8

ZAPRET=1.0.9
DESCRIPTION="Opens blocked sites with one button (GUI, CLI and service around zapret2)"
HOMEPAGE="https://github.com/canersin/unhush"
SRC_URI="https://github.com/canersin/unhush/archive/refs/tags/v${PV}.tar.gz -> ${P}.tar.gz
	https://github.com/bol-van/zapret2/releases/download/v${ZAPRET}/zapret2-v${ZAPRET}.tar.gz"
LICENSE="GPL-3 MIT"
SLOT="0"
KEYWORDS="~amd64 ~arm64"
# cargo downloads the crates listed in Cargo.lock
RESTRICT="network-sandbox strip"
RDEPEND="net-firewall/nftables"
BDEPEND="|| ( dev-lang/rust dev-lang/rust-bin )"
QA_PREBUILT="usr/lib/unhush/engine/*"

src_unpack() {
	unpack "${P}.tar.gz"
}

src_compile() {
	CARGO_HOME="${T}/cargo" CARGO_TARGET_DIR=target cargo build --locked --release || die
}

src_install() {
	local engine=linux-x86_64
	use arm64 && engine=linux-arm64
	ENGINE_ARCHIVE="${DISTDIR}/zapret2-v${ZAPRET}.tar.gz" sh packaging/fetch-engine.sh ${engine} "${T}/engine" || die
	sh packaging/linux/stage.sh "${D}" /usr/lib/unhush target/release target/release "${T}/engine" || die
}

pkg_postinst() {
	if [[ -n ${REPLACING_VERSIONS} ]]; then
		"${EROOT}/usr/lib/unhush/unhush-service" refresh
	else
		elog 'Open Unhush, or run "unhush setup" to install the background service.'
	fi
}

pkg_prerm() {
	[[ -n ${REPLACED_BY_VERSION} ]] || "${EROOT}/usr/lib/unhush/unhush-service" uninstall
}

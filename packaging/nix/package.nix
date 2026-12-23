{ lib, stdenv, rustPlatform, fetchurl, makeWrapper, libGL, libxkbcommon, wayland, libX11, libXcursor, libXi, libXrandr }:
let
  zapret = fetchurl {
    url = "https://github.com/bol-van/zapret2/releases/download/v1.0.9/zapret2-v1.0.9.tar.gz";
    sha256 = "00144e38f19ad1a82e5671310fcf854f0a27a7af3a17e2038b027336eb8caac6";
  };
  engine = if stdenv.hostPlatform.isAarch64 then "linux-arm64" else "linux-x86_64";
in
rustPlatform.buildRustPackage {
  pname = "unhush";
  version = (lib.importTOML ../../Cargo.toml).workspace.package.version;
  src = lib.cleanSource ../..;
  cargoLock.lockFile = ../../Cargo.lock;
  cargoBuildFlags = [ "-p" "unhush" "-p" "unhush-service" "-p" "unhush-app" ];
  nativeBuildInputs = [ makeWrapper ];
  # The tests draw windows and need a graphics driver
  doCheck = false;
  # The engine is a static binary
  dontPatchELF = true;

  postInstall = ''
    ENGINE_ARCHIVE=${zapret} sh packaging/fetch-engine.sh ${engine} $out/lib/unhush/engine
    mv $out/bin/unhush $out/bin/unhush-service $out/bin/unhush-app $out/lib/unhush/
    ln -s $out/lib/unhush/unhush $out/bin/unhush
    makeWrapper $out/lib/unhush/unhush-app $out/bin/unhush-app \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [ libGL libxkbcommon wayland libX11 libXcursor libXi libXrandr ]}
    install -Dm644 packaging/linux/unhush.desktop $out/share/applications/unhush.desktop
    install -Dm644 desktop/assets/icon.png $out/share/icons/hicolor/256x256/apps/unhush.png
    install -Dm644 desktop/assets/icon.svg $out/share/icons/hicolor/scalable/apps/unhush.svg
  '';

  meta = {
    description = "Opens blocked sites with one button";
    homepage = "https://github.com/canersin/unhush";
    license = with lib.licenses; [ gpl3Only mit ];
    platforms = [ "x86_64-linux" "aarch64-linux" ];
    mainProgram = "unhush";
  };
}

{ lib, rustPlatform, dbus, inter, noto-fonts-color-emoji, makeWrapper }:
rustPlatform.buildRustPackage {
  pname = "pshellmaterial";
  version = "26.12.3";
  src = lib.cleanSource ../..;
  cargoLock = {
    lockFile = ../../Cargo.lock;
    # pshell-kit and the apps come from git, at the tags Cargo.lock names.
    allowBuiltinFetchGit = true;
  };
  nativeBuildInputs = [ makeWrapper ];
  doCheck = false; # run by the tests job
  installPhase = ''
    runHook preInstall
    patchShebangs packaging
    BIN=$(find target -path '*release/pshell' -type f | head -1) PREFIX=$out SYSCONFDIR=$out/etc PAM=login packaging/install.sh
    runHook postInstall
  '';
  postFixup = ''
    wrapProgram $out/bin/pshellmaterial --prefix PATH : ${lib.makeBinPath [ dbus ]} \
      --set-default PSHELL_FONTS ${inter}/share/fonts --set-default PSHELL_WALLPAPERS $out/share/pshellmaterial/wallpapers \
      --set-default PSHELL_EMOJI ${noto-fonts-color-emoji}/share/fonts/noto/NotoColorEmoji.ttf
    wrapProgram $out/bin/pshellmaterial-session --prefix PATH : ${lib.makeBinPath [ dbus ]}
  '';
  passthru.providedSessions = [ "pshellmaterial" ];
  meta = {
    description = "Android-style Material 3 shell for Linux phones and tablets";
    homepage = "https://github.com/poopware-laboratories/pShellMaterial";
    license = with lib.licenses; [ agpl3Plus gpl3Only asl20 cc0 mit bsd2 bsd3 zlib unicode-30 hpndSellVariant ];
    platforms = lib.platforms.linux;
    mainProgram = "pshellmaterial";
  };
}

{ lib, stdenvNoCC, python3, qt6, dbus, makeWrapper }:
let
  python = python3.withPackages (p: [ p.pyside6 p.dbus-python p.pygobject3 ]);
in
stdenvNoCC.mkDerivation {
  pname = "pshellmaterial";
  version = "26.12.0";
  src = lib.cleanSource ../..;
  nativeBuildInputs = [ qt6.wrapQtAppsHook makeWrapper ];
  buildInputs = [ python qt6.qtbase qt6.qtdeclarative qt6.qtwayland qt6.qtvirtualkeyboard qt6.qtsvg ];
  dontBuild = true;
  installPhase = ''
    runHook preInstall
    patchShebangs packaging
    PREFIX=$out SYSCONFDIR=$out/etc PAM=login packaging/install.sh
    runHook postInstall
  '';
  preFixup = ''
    qtWrapperArgs+=(--prefix PATH : ${lib.makeBinPath [ python dbus ]})
  '';
  dontWrapQtApps = true;      # the hook only finds compiled programs; these are scripts
  postFixup = ''
    wrapQtApp $out/bin/pshellmaterial
    wrapQtApp $out/bin/pshellmaterial-session
  '';
  passthru.providedSessions = [ "pshellmaterial" ];
  meta = {
    description = "Android-style Material 3 shell for Linux phones and tablets";
    homepage = "https://github.com/poopware-laboratories/pShellMaterial";
    license = with lib.licenses; [ agpl3Plus asl20 ];
    platforms = lib.platforms.linux;
    mainProgram = "pshellmaterial";
  };
}

{
  perSystem = {
    pkgs,
    toolchain,
    ...
  }: {
    devShells.default = let
      vusb = pkgs.fetchFromGitHub {
        owner = "obdev";
        repo = "v-usb";
        rev = "825abb82dd41936f384da74c54b1d462babda02c";
        hash = "sha256-sFK0X9NWbXS5QcM00icor9UAwqK72c1tnbkaGveyvCc=";
      };

      packages = with pkgs; [
        git
        toolchain
        just
        python3
        usbrelay
        avrdude
        pkgsCross.avr.stdenv.cc
      ];
    in
      pkgs.mkShell {
        name = "usbrelay";
        inherit packages;
        VUSB_DIR = "${vusb}/usbdrv";
        DIRENV_LOG_FORMAT = "";
      };
  };
}

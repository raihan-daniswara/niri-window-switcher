{
  description = "Niri Window Switcher - Workspace overview & drag-and-drop Alt-Tab switcher for Niri";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      niriWindowSwitcher = pkgs.rustPlatform.buildRustPackage {
        pname = "niri-window-switcher";
        version = "0.1.0";
        src = ./.;
        cargoLock.lockFile = ./Cargo.lock;
        nativeBuildInputs = [ pkgs.pkg-config ];
        buildInputs = [
          pkgs.gtk4
          pkgs.gtk4-layer-shell
        ];
      };
    in
    {
      packages.${system}.default = niriWindowSwitcher;

      homeManagerModules.default = { ... }: {
        home.packages = [ niriWindowSwitcher ];

        systemd.user.services.niri-window-switcher = {
          Unit = {
            Description = "Niri Window Switcher Daemon";
            PartOf = [ "graphical-session.target" ];
            After = [ "graphical-session.target" ];
          };
          Service = {
            ExecStart = "${niriWindowSwitcher}/bin/niri-window-switcher daemon";
            Restart = "on-failure";
            RestartSec = 2;
          };
          Install.WantedBy = [ "graphical-session.target" ];
        };
      };
    };
}

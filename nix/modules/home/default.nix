{
  config,
  inputs,
  moduleWithSystem,
  ...
}:
let
  supportedCompositors = config.sottomano.compositors;
in
{
  flake.homeModules.default = {
    imports = [
      inputs.niri-hm.homeModules.default
      (moduleWithSystem (
        { config }:
        let
          flakePackage = config.packages.default;
          flakeControlPackage = config.packages.sottomanoctl;
        in
        {
          config,
          options,
          lib,
          pkgs,
          osConfig ? { },
          ...
        }:
        let
          cfg = config.services.sottomano;
          tomlFormat = pkgs.formats.toml { };

        in
        {
          imports = [
            (lib.mkRemovedOptionModule [ "services" "sottomano" "umbra" "enable" ] ''
              Set services.sottomano.settings.theme.base16 to your dark and light base16 scheme files
              instead, for example umbra's config.services.umbra.schemeFiles: https://codeberg.org/wvhulle/sottomano/src/branch/main/docs/configuration.md#palette-from-base16-schemes
            '')
            (lib.mkRemovedOptionModule [ "services" "sottomano" "windowAgents" "kitty" "enable" ] ''
              Set kitty's remote control yourself: https://codeberg.org/wvhulle/sottomano/src/branch/main/docs/installation/companion-programs.md#kitty-remote-control
            '')
            (lib.mkRemovedOptionModule [ "services" "sottomano" "virtualMachines" "qmpSocket" "enable" ] ''
              Set QEMU_OPTS yourself: https://codeberg.org/wvhulle/sottomano/src/branch/main/docs/installation/companion-programs.md#qemu-qmp-socket
            '')
          ];

          options.services.sottomano = {
            enable = lib.mkEnableOption "sottomano bar";

            package = lib.mkOption {
              type = lib.types.package;
              default = flakePackage.override {
                inherit (cfg) compositors;
                withLibvirt = cfg.libvirtDomains.enable;
              };
              defaultText = lib.literalExpression "sottomano.packages.\${system}.default.override { inherit (config.services.sottomano) compositors; withLibvirt = config.services.sottomano.libvirtDomains.enable; }";
              description = "The sottomano package to install. The default is built for {option}`services.sottomano.compositors` and {option}`services.sottomano.libvirtDomains.enable`.";
            };

            compositors = lib.mkOption {
              type = lib.types.nonEmptyListOf (lib.types.enum supportedCompositors);
              default = supportedCompositors;
              example = [ "niri" ];
              description = ''
                Compositors whose support is compiled into the default package. Sottomano
                finds the running one from its socket variable at startup, so listing
                only the compositor you use makes a smaller build without changing
                behaviour.
              '';
            };

            libvirtDomains.enable = lib.mkOption {
              type = lib.types.bool;
              default = osConfig.virtualisation.libvirtd.enable or false;
              defaultText = lib.literalExpression "osConfig.virtualisation.libvirtd.enable or false";
              description = ''
                Whether to compile in libvirt support, so the QEMU machines group lists
                libvirt domains and switches them on and off. Links libvirt into the
                bar. On by default when home-manager runs as a NixOS module on a host
                with {option}`virtualisation.libvirtd.enable`.
              '';
            };

            systemdUnit = lib.mkOption {
              type = lib.types.bool;
              default = true;
              description = ''
                Whether to create a systemd user service that starts sottomano with
                {option}`wayland.systemd.target`, which defaults to
                graphical-session.target. Disable to spawn sottomano from a
                compositor-specific hook instead.
              '';
            };

            settings = lib.mkOption {
              inherit (tomlFormat) type;
              default = { };
              description = ''
                Contents of ~/.config/sottomano.toml, written verbatim. The running bar
                watches the file and applies changes in place. `sottomano
                default-config` prints every key with its default value. Secret files
                go in `settings.secrets` as paths (for example
                `settings.secrets.caldav_password = config.age.secrets.caldav.path`), so
                no secret enters the Nix store; `sottomano secrets` lists the keys.
              '';
            };

            shellIntegration = {
              enable = lib.mkOption {
                type = lib.types.bool;
                default = true;
                description = ''
                  Install sottomanoctl and add its hook to every shell enabled
                  through home-manager (nushell, bash, zsh and fish). The hook
                  reports each prompt and command to the bar, which labels terminal
                  windows with their directory and command and shows a toast when a
                  long command finishes in a window you are not looking at.
                '';
              };

              package = lib.mkOption {
                type = lib.types.package;
                default = flakeControlPackage;
                defaultText = lib.literalExpression "sottomano.packages.\${system}.sottomanoctl";
                description = "The sottomanoctl package whose hooks the shells load.";
              };
            };

            firefoxIntegration.enable = lib.mkEnableOption ''
              the Sottomano Browser Pages Firefox extension and its native host
              sottomano-browser-host from {option}`services.sottomano.shellIntegration.package`.
              The extension reports each Firefox window's site, favicon, sound,
              container and downloads, so the window list groups Firefox windows by
              site and mutes single tabs
            '';

            firefoxIntegration.windowPerTab = {
              enable = lib.mkEnableOption ''
                one Firefox tab per window: the extension moves every new tab into
                its own window, links open in new windows and the tab bar is hidden
              '';

              profile = lib.mkOption {
                type = lib.types.str;
                default = "default";
                description = ''
                  Name of the {option}`programs.firefox.profiles` entry whose link
                  preferences and tab bar
                  {option}`services.sottomano.firefoxIntegration.windowPerTab.enable`
                  changes.
                '';
              };
            };

          };

          config = lib.mkIf cfg.enable {
            home.packages = [
              cfg.package
            ]
            ++ lib.optional cfg.shellIntegration.enable cfg.shellIntegration.package;

            programs =
              let
                shellHook =
                  shellName: "${cfg.shellIntegration.package}/share/sottomanoctl/hooks/sottomano.${shellName}";
                hookedShell = shellName: cfg.shellIntegration.enable && config.programs.${shellName}.enable;
              in
              {
                nushell.extraConfig = lib.mkIf (hookedShell "nushell") (lib.mkAfter "use ${shellHook "nu"} *");
                bash.initExtra = lib.mkIf (hookedShell "bash") (lib.mkAfter "source ${shellHook "bash"}");
                zsh.initContent = lib.mkIf (hookedShell "zsh") (lib.mkAfter "source ${shellHook "zsh"}");
                fish.interactiveShellInit = lib.mkIf (hookedShell "fish") (
                  lib.mkAfter "source ${shellHook "fish"}"
                );
                firefox = lib.mkIf cfg.firefoxIntegration.enable {
                  nativeMessagingHosts = [ cfg.shellIntegration.package ];
                  policies.ExtensionSettings."browser-pages@sottomano.work" = {
                    installation_mode = "force_installed";
                    install_url = "https://addons.mozilla.org/firefox/downloads/latest/browser-pages@sottomano.work/latest.xpi";
                    private_browsing = true;
                  };
                  profiles = lib.mkIf cfg.firefoxIntegration.windowPerTab.enable {
                    ${cfg.firefoxIntegration.windowPerTab.profile} = {
                      settings = {
                        "browser.link.open_newwindow" = 2;
                        "browser.link.open_newwindow.restriction" = 0;
                        "browser.link.open_newwindow.override.external" = 2;
                        "browser.tabs.opentabfor.middleclick" = false;
                        "browser.tabs.loadBookmarksInTabs" = false;
                        "browser.search.openintab" = false;
                        "browser.urlbar.openintab" = false;
                        "toolkit.legacyUserProfileCustomizations.stylesheets" = true;
                      };
                      userChrome = builtins.readFile ../../../app-integration/src/browser/firefox/hide-tab-bar.css;
                    };
                  };
                };
              };

            services.sottomano.settings =
              lib.mkIf (cfg.firefoxIntegration.enable && cfg.firefoxIntegration.windowPerTab.enable)
                {
                  browser_windows.new_tab_placement = "own-window";
                };

            xdg.configFile = {
              "sottomano.toml" = lib.mkIf (cfg.settings != { }) {
                source = tomlFormat.generate "sottomano.toml" cfg.settings;
              };
              "systemd/user/sottomano.service" = lib.mkIf cfg.systemdUnit {
                source = "${cfg.package}/lib/systemd/user/sottomano.service";
              };
              "systemd/user/${config.wayland.systemd.target}.wants/sottomano.service" = lib.mkIf cfg.systemdUnit {
                source = "${cfg.package}/lib/systemd/user/sottomano.service";
              };
            };

            services.niri.settings.includes = lib.mkIf config.services.niri.enable [
              { path = "${cfg.package}/share/sottomano/include/niri.include"; }
            ];

            wayland.windowManager.sway.extraConfig = lib.mkIf config.wayland.windowManager.sway.enable ''
              include ${cfg.package}/share/sottomano/include/sway.include
            '';

            wayland.windowManager.hyprland.extraConfig =
              let
                hyprlandConfig = config.wayland.windowManager.hyprland;
              in
              lib.mkIf (hyprlandConfig.enable && hyprlandConfig.configType == "lua") (
                lib.mkAfter ''
                  dofile("${cfg.package}/share/sottomano/include/hyprland.include")
                ''
              );
          };
        }
      ))
    ];
  };
}

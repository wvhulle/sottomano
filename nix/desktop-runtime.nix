{ lib, ... }:
{
  perSystem =
    { pkgs, inputs', ... }:
    {
      options.sottomano.desktopRuntime = lib.mkOption {
        type = lib.types.lazyAttrsOf lib.types.raw;
        readOnly = true;
        description = "Runtime libraries, tools and environment the bar needs, shared by the package wrapper and the dev shell.";
      };

      config.sottomano.desktopRuntime = {
        runtimeDlopenLibraries = [
          pkgs.wayland
          pkgs.libxkbcommon
          pkgs.libGL
          pkgs.vulkan-loader
        ];

        allocatorEnv = {
          MALLOC_ARENA_MAX = "2";
          GLIBC_TUNABLES = "glibc.malloc.mmap_threshold=131072:glibc.malloc.trim_threshold=131072";
        };

        runtimeDeps = [
          pkgs.fontconfig
          pkgs.iproute2
          pkgs.networkmanager
          pkgs.modemmanager
          pkgs.bluez
          pkgs.inxi
          pkgs.wireplumber
          pkgs.pipewire
          pkgs.openssl
          pkgs.wireguard-tools
          pkgs.tailscale
          pkgs.xdg-utils
          pkgs.wl-clipboard
          pkgs.systemd
          inputs'.umbra.packages.default
        ];

        gsettingsRuntime = {
          binPath = "${pkgs.glib.bin}/bin";
          schemaDir = "${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}";
          gioModules = "${pkgs.dconf.lib}/lib/gio/modules";
        };

        soundThemeShare = lib.makeSearchPath "share" [
          pkgs.kdePackages.ocean-sound-theme
          pkgs.sound-theme-freedesktop
        ];
      };
    };
}

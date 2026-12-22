# Nix

The flake provides a package, a home-manager module and a NixOS module. NixOS is
the tested setup.

## On NixOS

Add the flake as an input and import both modules.

```nix
{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixpkgs-unstable";
    home-manager = {
      url = "github:nix-community/home-manager";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    sottomano = {
      url = "git+https://codeberg.org/wvhulle/sottomano";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  }

  outputs =
    { nixpkgs, home-manager, sottomano, ... }:
    {
      nixosConfigurations.laptop = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          ./configuration.nix
          sottomano.nixosModules.default
          home-manager.nixosModules.home-manager
          {
            programs.sottomano.enable = true;
            home-manager.users.alice = {
              imports = [ sottomano.homeModules.default ];
              services.sottomano.enable = true;
            };
          }
        ];
      };
    };
}
```

When home-manager runs niri or sway, the module includes the window styling
rules sottomano writes. Hyprland loads them from
[its own config](../compositors/hyprland.md#window-styling-rules).

## System module

Features that give users extra rights each create a group, named in the
read-only `programs.sottomano.groups`; you add the users. Settings in other
programs are on the [companion programs](companion-programs.md) page.

```nix
{ config, ... }:
{
  programs.sottomano = {
    enable = true;
    containerControl.enable = true;
    hibernateDelayControl.enable = true;
    tailnetPolicyToken = {
      enable = true;
      oauthClientEnvironmentFile = config.age.secrets.tailscale-oauth-client.path;
    };
    cpuPowerReading.enable = true;
    cacheCounters.enable = true;
    x3dPreferenceSwitching.enable = true;
  };

  users.users.alice.extraGroups = with config.programs.sottomano.groups; [
    containerControl
    hibernateDelayControl
    tailnetPolicyReaders
    "systemd-journal"
  ];
}
```

- `systemd-journal` lets the systemd and journal groups read the system journal.
- `containerControl` lets its group start, stop and restart systemd-nspawn and
  NixOS containers, microVMs and the Waydroid container. Any app running as a
  member can do the same.
- `hibernateDelayControl` lets its group set the hibernate delay from the bar.
- `tailnetPolicyToken` mints a Tailscale API token from an OAuth client with
  scope `policy_file:read` into `tailnetPolicyToken.path`. Point
  `settings.secrets.tailscale_api_token` at that path.
- `cpuPowerReading`, `cacheCounters` and `x3dPreferenceSwitching` are the
  [system pieces](system-setup.md) for the CPU power reading, L3 hit rates and
  the X3D switch. Turn `cpuPowerReading` off on machines shared with untrusted
  users.

## Home-manager module

```nix
{ config, ... }:
{
  services.sottomano = {
    enable = true;
    settings.secrets = {
      caldav_password = config.age.secrets.caldav-password.path;
      gh_auth_token = config.age.secrets.gh-auth-token.path;
    };
  };
}
```

- `settings` takes the keys of the
  [full default](../configuration.md#full-default) as Nix attributes and is
  written verbatim to `~/.config/sottomano.toml`.
- `settings.secrets` names the path of each secret file, so only the path
  enters the Nix store.
- `settings.theme.base16` takes a dark and a light base16 scheme file; with
  [umbra](https://codeberg.org/wvhulle/umbra) that is
  `{ inherit (config.services.umbra.schemeFiles) dark light; }`. See [palette
  from base16 schemes](../configuration.md#palette-from-base16-schemes).
- `compositors` lists the compositors compiled in; all three by default.
- `libvirtDomains.enable` compiles in libvirt domains for the QEMU machines
  group; on when the NixOS host enables `virtualisation.libvirtd`.
- `systemdUnit` adds the user service that starts the bar with the graphical
  session; on by default.

The home-manager module also works with
[standalone home-manager](https://github.com/nix-community/home-manager) on
other distributions.

## On other distributions

```bash
sh <(curl -L https://nixos.org/nix/install) --daemon
mkdir -p ~/.config/nix
echo "experimental-features = nix-command flakes" >> ~/.config/nix/nix.conf
nix profile install git+https://codeberg.org/wvhulle/sottomano
```

A Nix-built binary looks for GPU drivers where only NixOS has them. If it fails
to open its surfaces, start it through
[nixGL](https://github.com/nix-community/nixGL) or build it
[from source](from-source.md). Then run the [system setup](system-setup.md).
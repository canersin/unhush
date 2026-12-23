# services.unhush.enable = true; services.unhush.users = [ "me" ];
self:
{ config, lib, pkgs, ... }:
let
  cfg = config.services.unhush;
in
{
  options.services.unhush = {
    enable = lib.mkEnableOption "Unhush, which opens blocked sites";
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      description = "The Unhush package to use.";
    };
    users = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Users who may control the service without root. Each needs a fixed uid in users.users.";
    };
  };
  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ cfg.package ];
    networking.nftables.enable = lib.mkDefault true;
    systemd.services.unhush = {
      description = "Unhush background service";
      after = [ "network.target" ];
      wantedBy = [ "multi-user.target" ];
      serviceConfig = {
        ExecStart = "${cfg.package}/lib/unhush/unhush-service run" + lib.concatMapStrings (u: " --allow-uid ${toString config.users.users.${u}.uid}") cfg.users;
        Restart = "always";
        RestartSec = 2;
      };
    };
  };
}

self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.openrgb-effects;

  args = [
    "--server"
    cfg.server
    "--name"
    cfg.name
    "--fps"
    (toString cfg.fps)
    "--speed"
    (toString cfg.speed)
    "--saturation"
    (toString cfg.saturation)
    "--brightness"
    (toString cfg.brightness)
  ]
  ++ lib.optional cfg.verbose "--verbose"
  ++ cfg.extraArgs;
in
{
  options.services.openrgb-effects = {
    enable = lib.mkEnableOption "OpenRGB SDK effects client";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.system}.openrgb-effects;
      defaultText = lib.literalExpression "self.packages.${pkgs.system}.openrgb-effects";
      description = "Package providing the openrgb-effects executable.";
    };

    unitName = lib.mkOption {
      type = lib.types.str;
      default = "openrgb-effects";
      description = "Name of the systemd service unit.";
    };

    server = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:6742";
      description = "OpenRGB SDK server address.";
    };

    name = lib.mkOption {
      type = lib.types.str;
      default = "openrgb-effects";
      description = "Client name shown by the OpenRGB server.";
    };

    fps = lib.mkOption {
      type = lib.types.ints.positive;
      default = 10;
      description = "Animation frames per second.";
    };

    speed = lib.mkOption {
      type = lib.types.float;
      default = 4.0;
      description = "Hue degrees advanced per second.";
    };

    saturation = lib.mkOption {
      type = lib.types.ints.between 0 255;
      default = 255;
      description = "HSV saturation from 0 to 255.";
    };

    brightness = lib.mkOption {
      type = lib.types.ints.between 0 100;
      default = 100;
      description = "Brightness percentage from 0 to 100.";
    };

    verbose = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Log each sent color once per second.";
    };

    extraArgs = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Extra arguments passed to openrgb-effects.";
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.services.${cfg.unitName} = {
      description = "OpenRGB SpectrumCycling effects client";
      after = [
        "network.target"
        "openrgb.service"
      ];
      wants = [ "openrgb.service" ];
      bindsTo = [ "openrgb.service" ];
      wantedBy = [ "multi-user.target" ];

      serviceConfig = {
        Type = "simple";
        ExecStart = "${lib.getExe cfg.package} ${lib.escapeShellArgs args}";
        Restart = "on-failure";
        RestartSec = 2;
      };
    };
  };
}

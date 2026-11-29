self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.openrgb-effects;

  presetNames = [
    "static"
    "breathing"
    "spectrum-cycling"
    "rainbow"
    "wave"
    "starlight"
  ];

  selectedPresets = lib.filter (name: cfg.effect.${name} != null) presetNames;

  effectSpecFile = pkgs.writeText "openrgb-effects-${cfg.unitName}.json" (
    builtins.toJSON cfg.effectSpec
  );

  numberOption = description: default: {
    type = lib.types.number;
    inherit default description;
  };

  durationOption = description: default: {
    type = lib.types.str;
    inherit default description;
  };

  colorOption = {
    type = lib.types.str;
    description = "Hex color in #RRGGBB form.";
  };

  easingOption = default: {
    type = lib.types.enum [
      "linear"
      "sine-in-out"
      "cubic-in-out"
      "ease-in"
      "ease-out"
    ];
    inherit default;
    description = "Easing used between keyframes.";
  };

  blendOption = default: {
    type = lib.types.enum [
      "oklab"
      "hsv"
      "rgb"
    ];
    inherit default;
    description = "Color space used for interpolation.";
  };

  presetArgs =
    if cfg.effectSpec != null then
      [
        "--spec"
        "${effectSpecFile}"
      ]
    else if selectedPresets == [ ] then
      [ ]
    else
      let
        preset = lib.head selectedPresets;
        value = cfg.effect.${preset};
        str = toString;
      in
      if preset == "static" then
        [
          "static"
          "--color"
          value.color
        ]
      else if preset == "breathing" then
        [
          "breathing"
          "--color"
          value.color
          "--period"
          value.period
        ]
      else if preset == "spectrum-cycling" then
        [
          "spectrum-cycling"
          "--period"
          value.period
          "--saturation"
          (str value.saturation)
          "--steps"
          (str value.steps)
          "--easing"
          value.easing
          "--blend"
          value.blend
        ]
        ++ lib.optionals (value.colors != [ ]) [
          "--colors"
          (lib.concatStringsSep "," value.colors)
        ]
      else if preset == "rainbow" then
        [
          "rainbow"
          "--period"
          value.period
          "--saturation"
          (str value.saturation)
          "--wavelength"
          (str value.wavelength)
          "--steps"
          (str value.steps)
          "--easing"
          value.easing
          "--blend"
          value.blend
        ]
        ++ lib.optionals (value.colors != [ ]) [
          "--colors"
          (lib.concatStringsSep "," value.colors)
        ]
      else if preset == "wave" then
        [
          "wave"
          "--color"
          value.color
          "--period"
          value.period
          "--wavelength"
          (str value.wavelength)
          "--steps"
          (str value.steps)
        ]
      else
        [
          "starlight"
          "--color"
          value.color
          "--density"
          (str value.density)
          "--period"
          value.period
          "--steps"
          (str value.steps)
        ];

  args = [
    "--server"
    cfg.server
    "--connect-timeout"
    cfg.connectTimeout
    "--name"
    cfg.name
    "--fps"
    (toString cfg.fps)
  ]
  ++ lib.optionals (cfg.frames != null) [
    "--frames"
    (toString cfg.frames)
  ]
  ++ [
    "--brightness"
    (toString cfg.brightness)
    "--refresh"
    cfg.refreshInterval
  ]
  ++ lib.optionals (cfg.seed != null) [
    "--seed"
    (toString cfg.seed)
  ]
  ++ lib.optional cfg.verbose "--verbose"
  ++ presetArgs
  ++ cfg.extraArgs;
in
{
  options.services.openrgb-effects = {
    enable = lib.mkEnableOption "OpenRGB SDK effects client";

    package =
      let
        inherit (pkgs.stdenv.hostPlatform) system;
      in
      lib.mkOption {
        type = lib.types.package;
        default = self.packages.${system}.openrgb-effects;
        defaultText = lib.literalExpression "self.packages.${system}.openrgb-effects";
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

    connectTimeout = lib.mkOption {
      type = lib.types.str;
      default = "30s";
      description = "How long to wait for the OpenRGB server before exiting.";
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

    frames = lib.mkOption {
      type = lib.types.nullOr lib.types.ints.positive;
      default = null;
      description = "Number of frames to send before exiting; null runs forever.";
    };

    brightness = lib.mkOption {
      type = lib.types.ints.between 0 100;
      default = 100;
      description = "Brightness percentage from 0 to 100.";
    };

    seed = lib.mkOption {
      type = lib.types.nullOr lib.types.int;
      default = null;
      description = "Seed for weighted branch selection and generated presets.";
    };

    verbose = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Log the first color sent once per second.";
    };

    turnOffOnStop = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Set all LEDs to black when the service stops.";
    };

    refreshInterval = lib.mkOption {
      type = lib.types.str;
      default = "5s";
      description = "How often to refresh the OpenRGB controller list.";
    };

    effectSpec = lib.mkOption {
      type = lib.types.nullOr (lib.types.attrsOf lib.types.anything);
      default = null;
      description = "Generic static-scene state machine specification.";
    };

    effect = lib.mkOption {
      default = { };
      description = "Effect preset to expand into a static-scene state machine.";
      type = lib.types.submodule {
        options = {
          static = lib.mkOption {
            type = lib.types.nullOr (
              lib.types.submodule {
                options.color = lib.mkOption colorOption;
              }
            );
            default = null;
          };

          breathing = lib.mkOption {
            type = lib.types.nullOr (
              lib.types.submodule {
                options = {
                  color = lib.mkOption colorOption;
                  period = lib.mkOption (durationOption "Duration of a full breathing cycle." "2s");
                };
              }
            );
            default = null;
          };

          spectrum-cycling = lib.mkOption {
            type = lib.types.nullOr (
              lib.types.submodule {
                options = {
                  period = lib.mkOption (durationOption "Duration of a full palette cycle." "90s");
                  saturation = lib.mkOption {
                    type = lib.types.ints.between 0 255;
                    default = 255;
                    description = "Saturation for the built-in hue palette.";
                  };
                  colors = lib.mkOption {
                    type = lib.types.listOf lib.types.str;
                    default = [ ];
                    description = "Optional palette replacing the built-in hue wheel.";
                  };
                  steps = lib.mkOption {
                    type = lib.types.ints.positive;
                    default = 90;
                    description = "Number of generated keyframes.";
                  };
                  easing = lib.mkOption (easingOption "linear");
                  blend = lib.mkOption (blendOption "hsv");
                };
              }
            );
            default = null;
          };

          rainbow = lib.mkOption {
            type = lib.types.nullOr (
              lib.types.submodule {
                options = {
                  period = lib.mkOption (durationOption "Duration of a full gradient cycle." "12s");
                  saturation = lib.mkOption {
                    type = lib.types.ints.between 0 255;
                    default = 255;
                    description = "Saturation for the built-in hue palette.";
                  };
                  wavelength = lib.mkOption (numberOption "LEDs per palette repetition." 24.0);
                  colors = lib.mkOption {
                    type = lib.types.listOf lib.types.str;
                    default = [ ];
                    description = "Optional palette replacing the built-in hue wheel.";
                  };
                  steps = lib.mkOption {
                    type = lib.types.ints.positive;
                    default = 60;
                    description = "Number of generated keyframes.";
                  };
                  easing = lib.mkOption (easingOption "linear");
                  blend = lib.mkOption (blendOption "hsv");
                };
              }
            );
            default = null;
          };

          wave = lib.mkOption {
            type = lib.types.nullOr (
              lib.types.submodule {
                options = {
                  color = lib.mkOption colorOption;
                  period = lib.mkOption (durationOption "Duration of a full wave cycle." "2s");
                  wavelength = lib.mkOption (numberOption "LEDs per wave period." 24.0);
                  steps = lib.mkOption {
                    type = lib.types.ints.positive;
                    default = 60;
                    description = "Number of generated keyframes.";
                  };
                };
              }
            );
            default = null;
          };

          starlight = lib.mkOption {
            type = lib.types.nullOr (
              lib.types.submodule {
                options = {
                  color = lib.mkOption colorOption;
                  density = lib.mkOption {
                    type = lib.types.number;
                    default = 20.0;
                    description = "Average percentage of lit LEDs.";
                  };
                  period = lib.mkOption (durationOption "Duration of a full starlight cycle." "2s");
                  steps = lib.mkOption {
                    type = lib.types.ints.positive;
                    default = 30;
                    description = "Number of generated keyframes.";
                  };
                };
              }
            );
            default = null;
          };
        };
      };
    };

    extraArgs = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Extra arguments passed to openrgb-effects.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = lib.length selectedPresets <= 1 && (cfg.effectSpec == null || selectedPresets == [ ]);
        message = "services.openrgb-effects: configure effectSpec, one effect preset, or neither.";
      }
      {
        assertion = cfg.seed == null || cfg.seed >= 0;
        message = "services.openrgb-effects.seed must not be negative.";
      }
    ];

    systemd.services.${cfg.unitName} = {
      description = "OpenRGB scene-based effects client";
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
        ExecStopPost = lib.mkIf cfg.turnOffOnStop "-${lib.getExe cfg.package} ${
          lib.escapeShellArgs [
            "--server"
            cfg.server
            "--connect-timeout"
            "5s"
            "--name"
            "${cfg.name}-off"
            "--frames"
            "10"
            "static"
            "--color"
            "#000000"
          ]
        }";
        Restart = "on-failure";
        RestartSec = 2;
      };
    };
  };
}

{
  description = "translator — v1 typed Signal and Datom boundary, and the text lanes and pair launcher every translator shares";

  inputs = {
    base.url = "github:LiGoldragon/build-base";
    # The generator that regenerates each committed Ethos generation for its
    # check: 36.0.0, the one the nexus crates are generated with.
    ethos-zero = {
      url = "github:LiGoldragon/ethos-zero/e6081fccf52a60b8facd8f66b79f733f5e093689";
      inputs.base.follows = "base";
    };
  };

  # Cargo.nix is generated from Cargo.lock by the build base's crate2nix and
  # committed, so evaluation imports no derivation:
  #   nix shell github:LiGoldragon/build-base#toolchain github:LiGoldragon/build-base#crate2nix -c crate2nix generate
  outputs =
    { self, base, ethos-zero }:
    base.lib.workspaceOutputs {
      cargoNix = ./Cargo.nix;

      # Every test runs with every feature on.
      memberChecks =
        { check, ... }:
        {
          translator = check "translator" [ "default" "datom" "text" "unix" ];
          translator-client = check "translator-client" [ "default" "datom" ];
          translator-serving = check "translator-serving" [ "default" "datom" "text" ];
        };

      extraChecks =
        { pkgs, toolchain, check, doc, ... }:
        let
          generator = ethos-zero.packages.${pkgs.stdenv.hostPlatform.system}.default;
          generated = name: declaration: committed:
            pkgs.runCommand "translator-${name}-generated" {
              inherit generator declaration committed;
              # The generator's input limits, read as its users' are.
              configuration = ./checks/configuration;
            } ''
              export XDG_CONFIG_HOME="$configuration"
              temporary="$(mktemp -d)"
              "$generator/bin/ethos-zero" "Generate.{ [ $declaration ] $temporary }" | grep -q '^Generated'
              cmp "$temporary/$(basename "$declaration" .ethos).rs" "$committed"
              touch "$out"
            '';
        in
        {
          # The placement tests under the default feature set alone.
          test-default-placement = check "translator" [ "default" ];
          # translator-serving holds its kinds, errors and calls without `text`.
          serving-without-text = check "translator-serving" [ "default" ];
          identity-generated = generated "identity" ./identity.ethos ./generated/identity.rs;
          placement-generated = generated "placement" ./placement.ethos ./generated/placement.rs;
          client-generated = generated "client" ./crates/client/ethos/client.ethos ./crates/client/src/generated/client.rs;
          serving-generated = generated "serving" ./crates/serving/ethos/serving.ethos ./crates/serving/src/generated/serving.rs;
          # Every member is rustfmt-clean, as `cargo fmt --all --check` reads it
          # in development; each generated module is kept out by its
          # `#[rustfmt::skip]` and proved by its *-generated check instead.
          fmt = pkgs.runCommand "translator-fmt" { nativeBuildInputs = [ toolchain ]; } ''
            export HOME="$TMPDIR"
            cd ${./.}
            cargo fmt --all --check
            touch "$out"
          '';
          doc = doc "translator" [ "default" "datom" "text" "unix" ] [ "-D" "warnings" ];
          doc-translator-client = doc "translator-client" [ "default" "datom" ] [ "-D" "warnings" ];
          doc-translator-serving = doc "translator-serving" [ "default" "datom" "text" ] [ "-D" "warnings" ];
        };
    };
}

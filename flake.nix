{
  description = "translator — v1 typed Signal and Datom boundary, and the text lanes and pair launcher every translator shares";

  inputs = {
    base.url = "github:LiGoldragon/build-base";
    # The generator that checks committed Ethos projections.
    ethos-zero = {
      url = "github:LiGoldragon/ethos-zero/892d067224f7cc98e5708dd3ff5e94ce96c8ac3f";
      inputs.base.follows = "base";
    };
  };

  # Cargo.nix is generated from Cargo.lock by the build base's crate2nix and
  # committed, so evaluation imports no derivation:
  #   nix shell github:LiGoldragon/build-base#toolchain github:LiGoldragon/build-base#crate2nix -c crate2nix generate
  outputs =
    { self, base, ethos-zero }:
    let
      lib = base.inputs.nixpkgs.lib;
      arguments = {
        cargoNix = ./Cargo.nix;

        # Every test runs with every feature on.
        memberChecks =
          { check, ... }:
          {
            translator = check "translator" [ "default" "datom" "text" "unix" ];
            translator-client = check "translator-client" [ "default" "datom" ];
            translator-contract = check "translator-contract" [ "default" "datom" "process" ];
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
            # translator-contract holds its kinds and traits with no feature, as
            # a Nexus links it.
            contract-without-features = check "translator-contract" [ "default" ];
            # translator-serving holds its kinds, errors and calls without `text`.
            serving-without-text = check "translator-serving" [ "default" ];
            # translator-client's lane tests build and run without `datom`.
            client-without-datom = check "translator-client" [ "default" ];
            identity-generated = generated "identity" ./identity.ethos ./generated/identity.rs;
            placement-generated = generated "placement" ./placement.ethos ./generated/placement.rs;
            unix-generated = generated "unix" ./unix.ethos ./generated/unix.rs;
            client-generated = generated "client" ./crates/client/ethos/client.ethos ./crates/client/src/generated/client.rs;
            contract-generated = generated "contract" ./crates/contract/ethos/contract.ethos ./crates/contract/src/generated/contract.rs;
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
            doc-translator-contract = doc "translator-contract" [ "default" "datom" "process" ] [ "-D" "warnings" ];
            doc-translator-serving = doc "translator-serving" [ "default" "datom" "text" ] [ "-D" "warnings" ];
            # translator-serving's documentation links nothing `text` alone holds.
            doc-serving-without-text = doc "translator-serving" [ "default" ] [ "-D" "warnings" ];
            # A place file made by mkPlaceFile, the tool run over a datom.
            place-file = self.lib.${pkgs.stdenv.hostPlatform.system}.mkPlaceFile {
              placeName = "main";
              runtime = "/run/user/1000/nexus/main";
              state = "/home/example/.local/state/nexus/main place";
            };
          };
      };
      workspaces = lib.genAttrs base.lib.systems (system: base.lib.workspace.${system} arguments);
    in
    {
      packages = lib.mapAttrs (
        _: workspace:
        workspace.packages
        // {
          # nexus-configure, the one tool that compiles a place written in
          # datom into the place file every Nexus reads at start. Its
          # features are the build base's datom set, so the library it links
          # is the one a Nexus taking translator with text and unix links.
          nexus-configure = workspace.binaries "translator" [
            "default"
            "text"
            "unix"
          ];
        }
      ) workspaces;

      checks = lib.mapAttrs (_: workspace: workspace.checks) workspaces;

      devShells = lib.mapAttrs (_: workspace: { default = workspace.devShell; }) workspaces;

      lib = lib.genAttrs base.lib.systems (system: {
        # A Nexus's place file, its own derivation: nexus-configure run over
        # the place written in datom. The file is the output itself; a home
        # links it at nexus/<placeName>/<nexus-name>.signal.
        #   mkPlaceFile { placeName = "main"; runtime = "/run/user/1001/nexus/main";
        #                 state = "/home/li/.local/state/nexus/main"; }
        mkPlaceFile =
          {
            placeName,
            runtime,
            state,
          }:
          let
            pkgs = base.lib.contexts.${system}.pkgs;
            # Datom distinguishes opaque strings from bare atoms. Separators
            # such as a dot or a colon need no guillemets in a string.
            datomString =
              value:
              let
                delimiters = [
                  "{" "}" "[" "]" "⟦" "⟧" "<" ">" "«" "»" "(" ")" "⟨" "⟩"
                  "⟬" "⟭" "⟪" "⟫" "‹" "›" "⦃" "⦄" "⦅" "⦆" ";"
                ];
              in
              if value == "" || builtins.match ".*[[:space:]].*" value != null
                || lib.any (glyph: lib.hasInfix glyph value) delimiters
              then "«${value}»"
              else value;
            datom = pkgs.writeText "nexus-place-${placeName}.datom" ''
              { ${datomString placeName} ${datomString runtime} ${datomString state} }
            '';
          in
          pkgs.runCommand "nexus-place-${placeName}.signal" { } ''
            ${self.packages.${system}.nexus-configure}/bin/nexus-configure \
              "{ ${datom} $PWD/place.signal }"
            cp place.signal "$out"
          '';
      });
    };
}

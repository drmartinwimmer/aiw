{
  description = "Rust development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    {
      nixpkgs,
      rust-overlay,
      flake-utils,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
        };
        toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        rustPlatform = pkgs.makeRustPlatform {
          cargo = toolchain;
          rustc = toolchain;
        };
        aiwPackage = rustPlatform.buildRustPackage {
          pname = "aiw";
          version = "0.7.3"; # x-release-please-version
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeCheckInputs = [
            pkgs.direnv
            pkgs.fence
            pkgs.git
            pkgs.jujutsu
          ];
          # Nested user-namespace sandboxing (fence/bubblewrap) is unavailable inside the
          # Nix build sandbox; disable the `fence-sandbox-tests` feature during checkPhase
          # while keeping all other unit and integration tests (including non-sandbox
          # direnv tests) enabled.
          checkNoDefaultFeatures = true;
          preCheck = ''
            export HOME=$(mktemp -d)
            export XDG_DATA_HOME="$HOME/.local/share"
            export XDG_CONFIG_HOME="$HOME/.config"
            mkdir -p $HOME/bin
            cat << 'EOF' > $HOME/bin/agy
            #!/bin/sh
            echo "agy 1.1.24"
            EOF
            chmod +x $HOME/bin/agy
            cat << 'EOF' > $HOME/bin/claude
            #!/bin/sh
            echo "2.1.0 (Claude Code)"
            EOF
            chmod +x $HOME/bin/claude
            export PATH="$HOME/bin:$PATH"
          '';
          postInstall = ''
            install -Dm644 templates/fence.jsonc $out/share/aiw/fence.jsonc

            mkdir -p $out/share/bash-completion/completions $out/share/zsh/site-functions $out/share/fish/vendor_completions.d
            $out/bin/aiw completion bash > $out/share/bash-completion/completions/aiw
            $out/bin/aiw completion zsh > $out/share/zsh/site-functions/_aiw
            $out/bin/aiw completion fish > $out/share/fish/vendor_completions.d/aiw.fish
          '';
        };
        devShell = pkgs.mkShell {
          buildInputs = [
            toolchain
            pkgs.cargo-audit
          ];
        };
        envrcCheck =
          pkgs.runCommand "check-envrc"
            {
              nativeBuildInputs = [
                pkgs.shellcheck
                toolchain
              ];
            }
            ''
              shellcheck -s bash -e SC2148 ${./.envrc}
              expected_rust="$(sed -nE 's/^channel[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' ${./rust-toolchain.toml})"
              test -n "$expected_rust"
              rustc --version | grep -F "$expected_rust"
              touch "$out"
            '';
      in
      {
        # Development shell
        devShells.default = devShell;

        checks = {
          inherit devShell;
          envrc = envrcCheck;
        };

        packages = {
          default = aiwPackage;
          aiw = aiwPackage;
        };

        apps = {
          default = flake-utils.lib.mkApp {
            drv = aiwPackage;
          };
          aiw = flake-utils.lib.mkApp {
            drv = aiwPackage;
          };
        };
      }
    );
}

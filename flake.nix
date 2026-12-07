{
  description = "Pathfinder development environment";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs = { nixpkgs, ... }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
    in
    {
      devShells = nixpkgs.lib.genAttrs systems (system:
        let pkgs = import nixpkgs { inherit system; };
        in {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              rustfmt
              clippy
              rust-analyzer
              nodejs_22
              # The adding-parts skill's datasheet.py: Python runs it, uv
              # runs markitdown, poppler gives pdftotext, pdftoppm and
              # pdfinfo, and a library keeps its datasheets in Git LFS.
              python3
              uv
              poppler-utils
              git-lfs
            ];
            RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
          };
        });
    };
}

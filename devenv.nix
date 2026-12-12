{ pkgs, lib, config, inputs, ... }:

{
  languages = {
    rust = {
      enable = true;
      channel = "stable";
    };

    javascript = {
      enable = true;
      bun = {
        enable = true;
        install.enable = true;
      };
    };
  };

  enterShell = ''
    if ! test -f .devenv/state/cargo-install/bin/tauri-driver; then
      CARGO_INSTALL_ROOT=$PWD/.devenv/state/cargo-install cargo install tauri-driver
    fi

    if [[ -n $SSH_CLIENT ]]; then
      export LIBGL_ALWAYS_SOFTWARE=1
      export NO_AT_BRIDGE=1
    fi
  '';

  packages = with pkgs; [
    sqlx-cli
    openssl
    pkg-config
    nodejs_22
    gtk3
    cairo
    pango
    libcanberra-gtk3
    libcanberra
    librsvg
    mesa-demos
    xdotool
    cargo-audit
    cargo-outdated
    mesa
    libGL
    libsoup_3
    wayland
    webkitgtk_4_1
    glib
    at-spi2-atk
    xorg-server
  ];

  env = {
    # Read packs straight from the repo during development.
    HERMES_PACKS_DIR = "${config.devenv.root}/packs";
    GTK_PATH = "${pkgs.libcanberra-gtk3}/lib/gtk-3.0";
    GDK_BACKEND = "x11";
    WEBKIT_DISABLE_DMABUF_RENDERER = "1";
    LIBGL_ALWAYS_SOFTWARE = "1";
    NO_AT_BRIDGE = "1";
    PKG_CONFIG_PATH = lib.concatStringsSep ":" [
      "${pkgs.openssl.dev}/lib/pkgconfig"
      "${pkgs.wayland.dev}/lib/pkgconfig"
      "${pkgs.glib.dev}/lib/pkgconfig"
      "${pkgs.gtk3.dev}/lib/pkgconfig"
      "${pkgs.webkitgtk_4_1.dev}/lib/pkgconfig"
      "${pkgs.cairo.dev}/lib/pkgconfig"
      "${pkgs.pango.dev}/lib/pkgconfig"
      "${pkgs.at-spi2-atk.dev}/lib/pkgconfig"
    ];
    EGL_DRIVERS_PATH = "${pkgs.mesa.drivers}/lib/dri";
    __EGL_VENDOR_LIBRARY_DIRS = "${pkgs.mesa.drivers}/share/glvnd/egl_vendor.d";
    LD_LIBRARY_PATH = lib.concatStringsSep ":" [
      "${pkgs.mesa.drivers}/lib"
      "${pkgs.libGL}/lib"
      "${pkgs.webkitgtk_4_1}/lib"
    ];
    GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules/";
  };
}

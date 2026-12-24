{{flutter_js}}
{{flutter_build_config}}

// Everything comes from this server, never from Google's. Flutter normally downloads a font for
// characters that Roboto lacks; with a local address it doesn't find one and shows a box instead.
_flutter.loader.load({
  config: {
    canvasKitBaseUrl: "canvaskit/",
    fontFallbackBaseUrl: "fallback-fonts/",
  },
});

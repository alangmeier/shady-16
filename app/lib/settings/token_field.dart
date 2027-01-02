/// The field for the access token, in the form that password managers can fill on each platform.
library;

export 'token_field_native.dart' if (dart.library.js_interop) 'token_field_web.dart';

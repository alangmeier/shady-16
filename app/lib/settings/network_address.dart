/// Whether [host] is on this machine, the home network or a VPN, going by its name or address
/// alone. There, plain HTTP is common and fine; anywhere else it exposes the token.
bool isPrivateHost(String host) {
  final name = host.toLowerCase();
  if (name.contains(':')) return _isPrivateIPv6(name);
  final ipv4 = _parseIPv4(name);
  if (ipv4 != null) return _isPrivateIPv4(ipv4);
  // A name without a dot can't be a public one.
  return !name.contains('.') || _privateSuffixes.any(name.endsWith);
}

const _privateSuffixes = [
  '.localhost',
  '.local',
  '.lan',
  '.home',
  '.home.arpa',
  '.internal',
  '.fritz.box',
  // Tailscale: the VPN encrypts the traffic.
  '.ts.net',
];

List<int>? _parseIPv4(String text) {
  final parts = [for (final part in text.split('.')) int.tryParse(part)];
  final valid = parts.length == 4 && parts.every((p) => p != null && p >= 0 && p <= 255);
  return valid ? parts.cast<int>() : null;
}

bool _isPrivateIPv4(List<int> ip) => switch (ip) {
      [10 || 127, ...] => true,
      [172, >= 16 && <= 31, ...] => true,
      [192, 168, ...] => true,
      [169, 254, ...] => true, // Link-local.
      [100, >= 64 && <= 127, ...] => true, // Tailscale and other carrier-grade NAT.
      _ => false,
    };

/// Loopback, link-local (`fe80::/10`) and unique local (`fc00::/7`) addresses.
bool _isPrivateIPv6(String ip) => ip == '::1' || RegExp('^(fe[89ab]|f[cd])[0-9a-f]*:').hasMatch(ip);

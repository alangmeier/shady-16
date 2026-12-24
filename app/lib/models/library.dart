import 'package:flutter/foundation.dart';

@immutable
class PhotoLibrary {
  const PhotoLibrary({required this.id, required this.name, required this.kind});

  factory PhotoLibrary.fromJson(Map<String, dynamic> json) => PhotoLibrary(
        id: json['id'] as String,
        name: json['name'] as String,
        kind: json['kind'] as String,
      );

  final String id;
  final String name;

  /// `folder` or `immich`.
  final String kind;

  // Identity is the id, so a refreshed list still matches the selected library.
  @override
  bool operator ==(Object other) => other is PhotoLibrary && other.id == id;

  @override
  int get hashCode => id.hashCode;
}

@immutable
class Asset {
  const Asset({
    required this.id,
    required this.name,
    this.date,
    this.edited = false,
  });

  factory Asset.fromJson(Map<String, dynamic> json) => Asset(
        id: json['id'] as String,
        name: json['name'] as String,
        date: json['date'] as String?,
        edited: json['edited'] == true,
      );

  final String id;
  final String name;
  final String? date;
  final bool edited;

  Asset copyWith({bool? edited}) =>
      Asset(id: id, name: name, date: date, edited: edited ?? this.edited);
}

@immutable
class AssetPage {
  const AssetPage(this.assets, this.nextCursor);

  factory AssetPage.fromJson(Map<String, dynamic> json) => AssetPage(
        (json['assets'] as List<dynamic>)
            .map((a) => Asset.fromJson(a as Map<String, dynamic>))
            .toList(),
        json['next_cursor'] as String?,
      );

  final List<Asset> assets;
  final String? nextCursor;
}

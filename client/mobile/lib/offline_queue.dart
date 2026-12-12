import 'dart:convert';

import 'package:shared_preferences/shared_preferences.dart';

import 'package:mobile/device_settings.dart';

/// A change made while the server couldn't be reached, waiting to be sent (design.md §15.8).
class QueuedRequest {
  QueuedRequest({required this.id, required this.method, required this.path, this.body, required this.description, required this.queuedAt});

  /// Sent as `X-Client-Request-Id`, so the server applies the change once however often it is sent.
  final String id;
  final String method;
  final String path;
  final String? body;

  /// What it does, for people: "Receive pallet P-1".
  final String description;
  final DateTime queuedAt;

  factory QueuedRequest.fromJson(Map<String, dynamic> json) => QueuedRequest(
        id: json['id'] as String,
        method: json['method'] as String,
        path: json['path'] as String,
        body: json['body'] as String?,
        description: json['description'] as String,
        queuedAt: DateTime.parse(json['queuedAt'] as String),
      );

  Map<String, dynamic> toJson() =>
      {'id': id, 'method': method, 'path': path, 'body': body, 'description': description, 'queuedAt': queuedAt.toUtc().toIso8601String()};
}

/// The queue, saved on the device so it survives a restart.
class OfflineQueue {
  OfflineQueue._(this._prefs, this._items);

  static const _key = 'offlineQueue';
  final SharedPreferences? _prefs;
  final List<QueuedRequest> _items;

  /// Changes the server refused when they were finally sent, with its reason.
  final List<String> failures = [];

  static Future<OfflineQueue> load() async {
    final prefs = await SharedPreferences.getInstance();
    final saved = prefs.getString(_key);
    final items = <QueuedRequest>[];
    if (saved != null) {
      try {
        items.addAll((jsonDecode(saved) as List<dynamic>).map((e) => QueuedRequest.fromJson(e as Map<String, dynamic>)));
      } catch (_) {
        // A corrupt queue is dropped rather than blocking the app.
      }
    }
    return OfflineQueue._(prefs, items);
  }

  factory OfflineQueue.inMemory() => OfflineQueue._(null, []);

  List<QueuedRequest> get items => List.unmodifiable(_items);
  int get length => _items.length;
  bool get isEmpty => _items.isEmpty;

  Future<QueuedRequest> add({required String method, required String path, String? body, required String description}) async {
    final item = QueuedRequest(
      id: DeviceSettings.newDeviceId(),
      method: method,
      path: path,
      body: body,
      description: description,
      queuedAt: DateTime.now(),
    );
    _items.add(item);
    await _save();
    return item;
  }

  Future<void> remove(String id) async {
    _items.removeWhere((i) => i.id == id);
    await _save();
  }

  Future<void> _save() async => _prefs?.setString(_key, jsonEncode(_items.map((i) => i.toJson()).toList()));
}

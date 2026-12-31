import 'dart:math';

import 'package:shared_preferences/shared_preferences.dart';

/// Settings that belong to this installation of the app, saved on the device.
class DeviceSettings {
  static const _hostNameKey = 'hostName';
  static const _deviceIdKey = 'deviceId';
  static const _tenantKey = 'tenant';

  /// The server used until one is entered in Settings.
  static const defaultHostName = 'http://localhost:8080';

  DeviceSettings._(this._prefs, this.hostName, this.deviceId, [this.tenant = '']);

  final SharedPreferences? _prefs;

  /// The OpenWMS server, e.g. `http://192.168.1.28:8080`.
  String hostName;

  /// This installation's id. An admin registers it with a worker's badge in the web app;
  /// badge logins are accepted only from the registered device.
  final String deviceId;

  /// The organization (tenant) to sign in to; empty for the server's main one (design.md §15.4).
  String tenant;

  /// Loads the saved settings, creating the device id on first launch.
  static Future<DeviceSettings> load() async {
    final prefs = await SharedPreferences.getInstance();
    var deviceId = prefs.getString(_deviceIdKey);
    if (deviceId == null || deviceId.isEmpty) {
      deviceId = newDeviceId();
      await prefs.setString(_deviceIdKey, deviceId);
    }
    final hostName = prefs.getString(_hostNameKey) ?? defaultHostName;
    return DeviceSettings._(prefs, hostName, deviceId, prefs.getString(_tenantKey) ?? '');
  }

  /// Settings that aren't saved, for tests.
  factory DeviceSettings.inMemory({String hostName = defaultHostName, String? deviceId, String tenant = ''}) =>
      DeviceSettings._(null, hostName, deviceId ?? newDeviceId(), tenant);

  Future<void> saveHostName(String value) async {
    hostName = value.trim();
    await _prefs?.setString(_hostNameKey, hostName);
  }

  Future<void> saveTenant(String value) async {
    tenant = value.trim().toLowerCase();
    await _prefs?.setString(_tenantKey, tenant);
  }

  /// Zones chosen on this device, by user, when there is no saved store (tests)
  final Map<String, String> _zones = {};

  /// The zone [user] last chose on this device (KI-74); empty for all zones.
  String zoneFor(String user) => user.isEmpty ? '' : (_prefs?.getString('zone:$user') ?? _zones[user] ?? '');

  /// Remembers [user]'s zone on this device, so it is still set when the app opens again.
  Future<void> saveZone(String user, String zone) async {
    if (user.isEmpty) return;
    _zones[user] = zone;
    await _prefs?.setString('zone:$user', zone);
  }

  /// A random version 4 UUID, from the platform's secure random source.
  static String newDeviceId([Random? random]) {
    final rng = random ?? Random.secure();
    final bytes = List<int>.generate(16, (_) => rng.nextInt(256));
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    final hex = bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
    return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-${hex.substring(12, 16)}-'
        '${hex.substring(16, 20)}-${hex.substring(20)}';
  }
}

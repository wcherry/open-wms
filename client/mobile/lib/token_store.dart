import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Where the login token is kept between launches (design.md §15.8): the platform keychain
/// (iOS) or keystore-encrypted storage (Android), never plain preferences.
///
/// It holds the short-lived access token and the refresh token that renews it (design.md §24.1).
abstract class TokenStore {
  Future<String?> read();
  Future<void> write(String token);
  Future<String?> readRefresh();
  Future<void> writeRefresh(String token);

  /// Forgets both tokens.
  Future<void> clear();
}

class SecureTokenStore implements TokenStore {
  static const _key = 'openwms.token';
  static const _refreshKey = 'openwms.refreshToken';
  final FlutterSecureStorage _storage = const FlutterSecureStorage();

  Future<String?> _read(String key) async {
    try {
      return await _storage.read(key: key);
    } catch (_) {
      // A keychain that can't be read (e.g. restored to another device) means logged out.
      return null;
    }
  }

  @override
  Future<String?> read() => _read(_key);

  @override
  Future<void> write(String token) => _storage.write(key: _key, value: token);

  @override
  Future<String?> readRefresh() => _read(_refreshKey);

  @override
  Future<void> writeRefresh(String token) => _storage.write(key: _refreshKey, value: token);

  @override
  Future<void> clear() async {
    await _storage.delete(key: _key);
    await _storage.delete(key: _refreshKey);
  }
}

/// For tests.
class MemoryTokenStore implements TokenStore {
  String? token;
  String? refreshToken;

  @override
  Future<String?> read() async => token;

  @override
  Future<void> write(String value) async => token = value;

  @override
  Future<String?> readRefresh() async => refreshToken;

  @override
  Future<void> writeRefresh(String value) async => refreshToken = value;

  @override
  Future<void> clear() async {
    token = null;
    refreshToken = null;
  }
}

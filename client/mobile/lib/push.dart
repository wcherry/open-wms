// Mobile push (design.md §24.5): the app sends this device's push token to the server after
// sign-in and whenever it changes. Where the token comes from is a [PushTokenSource]: Firebase
// Cloud Messaging in a build set up with the organization's Firebase project, [NoPushTokens]
// otherwise, so the app works the same without it (the in-app feed still shows everything).
import 'dart:async';

import 'package:material_ui/material_ui.dart';

/// Gives the device's push token (FCM registration token).
abstract class PushTokenSource {
  /// ANDROID or IOS
  String get platform;

  /// Asks for permission if needed; null when the user refused or push isn't available.
  Future<String?> token();

  /// New tokens, when the provider rotates them.
  Stream<String> get tokenChanges;
}

/// No push provider in this build.
class NoPushTokens implements PushTokenSource {
  const NoPushTokens();
  @override
  String get platform => 'ANDROID';
  @override
  Future<String?> token() async => null;
  @override
  Stream<String> get tokenChanges => const Stream.empty();
}

/// Keeps the server's copy of this device's token current while the user is signed in.
class PushRegistration {
  PushRegistration(this.register, this.source);

  /// Sends a token to the server (`Service.registerPushToken`).
  final Future<void> Function(String token, String platform) register;
  final PushTokenSource source;
  StreamSubscription<String>? _changes;

  /// After sign-in. Never throws: without a token there is simply no push.
  Future<void> start() async {
    await stop();
    try {
      final token = await source.token();
      if (token != null && token.isNotEmpty) await register(token, source.platform);
    } catch (e) {
      debugPrint('Push registration failed: $e');
    }
    _changes = source.tokenChanges.listen((t) => register(t, source.platform).catchError((Object e) => debugPrint('Push token update failed: $e')));
  }

  /// On sign-out (the server forgets the token itself).
  Future<void> stop() async {
    await _changes?.cancel();
    _changes = null;
  }
}

// Mobile push (design.md §24.5): the token is sent after sign-in and when it changes, and the
// settings screen shows what is pushed.
import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/push.dart';
import 'package:mobile/screens/settings_screen.dart';
import 'package:mobile/service.dart';

class FakeTokens implements PushTokenSource {
  final changes = StreamController<String>.broadcast();
  String? current = 'fcm-token-1';
  @override
  String get platform => 'IOS';
  @override
  Future<String?> token() async => current;
  @override
  Stream<String> get tokenChanges => changes.stream;
}

http.Response json(Object body, [int status = 200]) => http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

void main() {
  test('The push token is registered after sign-in and again when it changes', () async {
    final sent = <(String, Map<String, String>, Map<String, dynamic>)>[];
    final client = MockClient((request) async {
      if (request.url.path == '/api/me/device' && request.method == 'PUT') {
        sent.add((request.method, request.headers, jsonDecode(request.body) as Map<String, dynamic>));
        return http.Response('', 204);
      }
      return json({'message': 'not found'}, 404);
    });
    final settings = DeviceSettings.inMemory();
    final service = Service(settings, client: client, queue: OfflineQueue.inMemory());
    await service.setToken('access');
    final tokens = FakeTokens();
    final push = PushRegistration(service.registerPushToken, tokens);
    await push.start();
    expect(sent, hasLength(1));
    expect(sent.single.$3, {'pushToken': 'fcm-token-1', 'platform': 'IOS'});
    expect(sent.single.$2['X-Device-Id'], settings.deviceId);

    tokens.changes.add('fcm-token-2');
    await Future<void>.delayed(Duration.zero);
    expect(sent.last.$3['pushToken'], 'fcm-token-2');

    await push.stop();
    tokens.changes.add('fcm-token-3');
    await Future<void>.delayed(Duration.zero);
    expect(sent, hasLength(2), reason: 'nothing is sent after sign-out');
  });

  test('Without a push provider nothing is registered', () async {
    var calls = 0;
    final service = Service(DeviceSettings.inMemory(), client: MockClient((_) async { calls++; return http.Response('', 204); }), queue: OfflineQueue.inMemory());
    await PushRegistration(service.registerPushToken, const NoPushTokens()).start();
    expect(calls, 0);
  });

  testWidgets('Settings show and change what is pushed', (tester) async {
    Map<String, dynamic>? saved;
    var enabled = true;
    final client = MockClient((request) async {
      if (request.url.path == '/api/me/push-preferences') {
        if (request.method == 'PUT') saved = jsonDecode(request.body) as Map<String, dynamic>;
        return json({'enabled': enabled, 'preferences': saved ?? {'exceptions': true, 'tasks': true, 'printJobs': true}});
      }
      return json({'message': 'not found'}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: SettingsPanel(settings: service.settings, service: service)));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('pushTasks')), findsOneWidget);
    await tester.ensureVisible(find.byKey(const Key('pushTasks')));
    await tester.tap(find.byKey(const Key('pushTasks')));
    await tester.pumpAndSettle();
    expect(saved, {'exceptions': true, 'tasks': false, 'printJobs': true});
    expect(tester.widget<SwitchListTile>(find.byKey(const Key('pushTasks'))).value, isFalse);

    // A server without FCM says so instead.
    enabled = false;
    await tester.pumpWidget(MaterialApp(home: SettingsPanel(key: const Key('again'), settings: service.settings, service: service)));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('pushOff')), findsOneWidget);
    expect(find.byKey(const Key('pushTasks')), findsNothing);
  });
}

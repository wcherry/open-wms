import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/app_version.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/count_screen.dart';
import 'package:mobile/screens/login_screen.dart';
import 'package:mobile/screens/next_task_screen.dart';
import 'package:mobile/service.dart';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

const count = {
  'id': 3, 'warehouseId': 1, 'storageId': 12, 'storageName': 'Fresh Veggies', 'storageScanCode': 'LOC-1', 'scheduledFor': '2026-12-17',
  'status': 'PENDING', 'variances': 0,
  'lines': [
    {'lotId': 30, 'sku': 'S-1', 'name': 'Strawberries', 'lotScanCode': 'LOT-A', 'palletScanCode': 'P-1', 'expectedQty': 777},
    {'lotId': 31, 'sku': 'S-2', 'lotScanCode': 'LOT-B', 'expectedQty': 888},
  ],
};

void main() {
  testWidgets('A count is blind, checks the location, and is submitted through the offline queue', (tester) async {
    var online = true;
    final sent = <String>[];
    final client = MockClient((request) async {
      if (request.method == 'GET' && request.url.path == '/api/cycle-counts/3') return json(count);
      if (!online) throw const SocketException('no network');
      sent.add('${request.method} ${request.url.path}');
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: CountScreen(service: service, countId: 3, taskId: 9)));
    await tester.pumpAndSettle();
    expect(sent, ['PUT /api/tasks/9/start']);

    await tester.enterText(find.byKey(const Key('scanCountLocation')), 'LOC-2');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pump();
    expect(find.textContaining('Wrong location'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('scanCountLocation')), 'loc-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();

    // Blind: what the system expects isn't shown.
    expect(find.textContaining('777'), findsNothing);
    expect(find.textContaining('888'), findsNothing);
    expect(find.text('S-1 Strawberries'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('counted-30')), '40');
    await tester.tap(find.byKey(const Key('submitCount')));
    await tester.pump();
    expect(find.textContaining('Enter what you found for S-2'), findsOneWidget);

    online = false;
    await tester.enterText(find.byKey(const Key('counted-31')), '0');
    await tester.tap(find.byKey(const Key('submitCount')));
    await tester.pumpAndSettle();
    expect(find.textContaining('saved offline'), findsOneWidget);
    final queued = service.queue.items.single;
    expect((queued.method, queued.path), ('PUT', '/api/cycle-counts/3'));
    expect(jsonDecode(queued.body!), {
      'lines': [
        {'lotId': 30, 'countedQty': 40},
        {'lotId': 31, 'countedQty': 0},
      ],
    });
    online = true;
    expect(await service.flushQueue(), 1);
    expect(sent.last, 'PUT /api/cycle-counts/3');
  });

  testWidgets('A serial-tracked lot whose count is off asks for the serials found (KI-85)', (tester) async {
    Object? body;
    final client = MockClient((request) async {
      if (request.method == 'GET') {
        return json({...count, 'lines': [
          {'lotId': 30, 'sku': 'S-1', 'expectedQty': 3, 'serialTracking': 'FULL', 'serialsOnHand': 3},
          {'lotId': 31, 'sku': 'S-2', 'expectedQty': 5, 'serialTracking': 'NONE', 'serialsOnHand': 0},
        ]});
      }
      body = jsonDecode(request.body);
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: CountScreen(service: service, countId: 3)));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('scanCountLocation')), 'LOC-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('serials-31')), findsNothing);
    await tester.enterText(find.byKey(const Key('counted-30')), '2');
    await tester.enterText(find.byKey(const Key('counted-31')), '4');
    Future<void> submit() async {
      await tester.ensureVisible(find.byKey(const Key('submitCount')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('submitCount')));
      await tester.pumpAndSettle();
    }

    await submit();
    expect(find.textContaining('scan the serials you found'), findsOneWidget);
    expect(body, isNull);
    await tester.enterText(find.byKey(const Key('serials-30')), 'A-1\nA-3\n');
    await submit();
    expect(body, {
      'lines': [
        {'lotId': 30, 'countedQty': 2, 'serials': ['A-1', 'A-3']},
        {'lotId': 31, 'countedQty': 4},
      ],
    });
  });

  testWidgets('Get next task opens a move on the move screen', (tester) async {
    final client = MockClient((request) async {
      if (request.url.path == '/api/mobile/tasks/next') {
        return json({'kind': 'MOVE', 'key': 'MOVE:6', 'status': 'ASSIGNED', 'taskId': 6, 'title': 'Move 45 x S', 'detail': 'From Fresh to Cooler B'});
      }
      if (request.url.path == '/api/tasks/6') {
        return json({'id': 6, 'warehouseId': 1, 'kind': 'MOVE', 'status': 'ASSIGNED', 'priority': 2, 'held': false, 'late': false, 'title': 'Move 45 x S',
          'events': [],
          'move': {'id': 6, 'kind': 'MOVE', 'warehouseId': 1, 'lotId': 1, 'qty': 45, 'sku': 'S', 'palletScanCode': 'P-1', 'fromStorageName': 'Fresh',
            'toStorageName': 'Cooler B', 'toStorageScanCode': 'COOL-B', 'priority': 2, 'status': 'ASSIGNED'}});
      }
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: NextTaskScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    expect(find.text('Move 45 x S'), findsOneWidget);
    await tester.tap(find.text('Start'));
    await tester.pumpAndSettle();
    expect(find.text('Move tasks'), findsOneWidget);
    expect(find.text('To Cooler B (COOL-B)'), findsOneWidget);
  });

  testWidgets('A task in progress is resumed or paused; a cluster pick can\'t be skipped', (tester) async {
    final calls = <String>[];
    var paused = false;
    final client = MockClient((request) async {
      calls.add('${request.method} ${request.url.path}');
      if (request.method == 'PUT' && request.url.path == '/api/tasks/5/pause') {
        paused = true;
        return json({});
      }
      return json({'kind': 'PICK', 'key': 'PICK:5', 'status': paused ? 'ASSIGNED' : 'IN_PROGRESS', 'taskId': 5, 'title': 'Pick 3 x S',
        'detail': 'For load 2', 'toteScanCode': 'T-1'});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: NextTaskScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    expect(find.text('Resume'), findsOneWidget);
    expect(find.byKey(const Key('skipTask')), findsNothing, reason: 'its tote is on the cart');
    await tester.tap(find.byKey(const Key('pauseTask')));
    await tester.pumpAndSettle();
    expect(calls, contains('PUT /api/tasks/5/pause'));
    expect(find.text('Start'), findsOneWidget);
    expect(find.byKey(const Key('pauseTask')), findsNothing);
  });

  testWidgets('An app too old for the server asks to be updated', (tester) async {
    final client = MockClient((request) async {
      expect(request.url.path, '/api/version');
      return json({'version': '9.0.0', 'minMobileBuild': appBuild + 1});
    });
    final service = Service(DeviceSettings.inMemory(), client: client);
    await tester.pumpWidget(MaterialApp(home: LoginScreen(title: 'OpenWMS', service: service)));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('updateApp')), findsOneWidget);
    expect(find.textContaining('needs build ${appBuild + 1}'), findsOneWidget);
  });

  testWidgets('A badge can be typed or sent by a wedge scanner, and a refusal is shown (KI-116)', (tester) async {
    final logins = <Map<String, dynamic>>[];
    var accept = false;
    final client = MockClient((request) async {
      if (request.url.path == '/api/version') return json({'version': '1.0.0', 'minMobileBuild': appBuild});
      if (request.url.path == '/api/pin/login') {
        logins.add(jsonDecode(request.body) as Map<String, dynamic>);
        if (!accept) return json({'status': 'fail', 'message': 'Invalid badge or PIN'}, 401);
        return json({'status': 'success', 'token': 't', 'expiresIn': 900, 'permissions': <String>[], 'tenant': 'default',
          'user': {'id': 2, 'username': 'jblack', 'emailAddress': 'j@example.com', 'role': 'user'}});
      }
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client);
    await tester.pumpWidget(MaterialApp(home: LoginScreen(title: 'OpenWMS', service: service), routes: {'/start': (_) => const Text('Started')}));
    await tester.pumpAndSettle();
    // A wedge scanner types the code and presses Enter, which moves to the PIN
    await tester.enterText(find.byKey(const Key('badgeCode')), ' 00000000-0000-4000-8000-000000000002 ');
    await tester.testTextInput.receiveAction(TextInputAction.next);
    await tester.pump();
    await tester.enterText(find.byKey(const Key('badgePin')), '12345');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(logins.single['badgeCode'], '00000000-0000-4000-8000-000000000002');
    expect(logins.single['badgePin'], '12345');
    expect(find.byKey(const Key('signInFailed')), findsOneWidget);

    accept = true;
    await tester.tap(find.text('Submit'));
    await tester.pumpAndSettle();
    expect(find.text('Started'), findsOneWidget);
  });

  testWidgets('A current app signs in as usual', (tester) async {
    final client = MockClient((request) async => json({'version': '1.0.0', 'minMobileBuild': appBuild}));
    final service = Service(DeviceSettings.inMemory(), client: client);
    await tester.pumpWidget(MaterialApp(home: LoginScreen(title: 'OpenWMS', service: service)));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('updateApp')), findsNothing);
  });
}

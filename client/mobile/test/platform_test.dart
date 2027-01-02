import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:image_picker/image_picker.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/api_models.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/adjust_screen.dart';
import 'package:mobile/screens/put_back_screen.dart';
import 'package:mobile/screens/inspect_screen.dart';
import 'package:mobile/screens/move_screen.dart';
import 'package:mobile/screens/build_pallet_screen.dart';
import 'package:mobile/screens/kit_build_screen.dart';
import 'package:mobile/screens/next_task_screen.dart';
import 'package:mobile/screens/receive_screen.dart';
import 'package:mobile/screens/pick_screen.dart';
import 'package:mobile/service.dart';
import 'package:mobile/token_store.dart';

/// A camera that returns a small JPEG at once.
class FakePicker extends ImagePicker {
  @override
  Future<XFile?> pickImage({required ImageSource source, double? maxWidth, double? maxHeight, int? imageQuality,
      CameraDevice preferredCameraDevice = CameraDevice.rear, bool requestFullMetadata = true}) async =>
      XFile.fromData(Uint8List.fromList([0xff, 0xd8, 0xff, 0xe0]), name: 'damage.jpg', mimeType: 'image/jpeg');
}

/// An unsigned token whose subject is [userId], as the server's tokens carry it.
String tokenFor(int userId) => 'x.${base64Url.encode(utf8.encode(jsonEncode({'sub': '$userId'}))).replaceAll('=', '')}.y';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

/// `GET /api/tasks/{id}` for a pick: the task with its pick.
Map<String, dynamic> pickTask(Map<String, dynamic> pick) => {
      'id': pick['id'], 'warehouseId': 1, 'kind': 'PICK', 'status': pick['status'], 'priority': 3, 'held': false, 'late': false,
      'title': 'Pick', 'events': [], 'pick': pick,
    };

void main() {
  test('Generated models read the server JSON', () {
    final task = WorkTask.fromJson({'kind': 'PUTAWAY', 'key': 'PUTAWAY:4', 'status': 'ASSIGNED', 'title': 'Put away pallet P-1', 'detail': 'Received today', 'palletId': 4});
    expect(task.palletId, 4);
    expect(task.loadId, isNull);
    expect(task.toJson()['key'], 'PUTAWAY:4');
    expect(Permission.values, contains(Permission.floorWork));
  });

  test('Changes made offline are queued and sent once, with the same request id', () async {
    var online = false;
    final seen = <String>[];
    final client = MockClient((request) async {
      if (!online) throw const SocketException('no network');
      seen.add(request.headers['X-Client-Request-Id']!);
      expect(request.headers['X-Device-Id'], 'device-1');
      return json({'id': 4, 'message': 'Received 2 lots'});
    });
    final service = Service(DeviceSettings.inMemory(deviceId: 'device-1'), client: client, queue: OfflineQueue.inMemory());

    final message = await service.receivePallet(9, 4);
    expect(message, contains('offline'));
    expect(service.queue.length, 1);
    final id = service.queue.items.single.id;

    expect(await service.flushQueue(), 0, reason: 'still offline');
    expect(service.queue.length, 1);

    online = true;
    expect(await service.flushQueue(), 1);
    expect(service.queue.isEmpty, isTrue);
    expect(seen, [id]);
  });

  test('A queued change the server refuses is dropped with its reason', () async {
    final queue = OfflineQueue.inMemory();
    await queue.add(method: 'PUT', path: '/api/pallets/4/putaway', body: '{}', description: 'Put pallet 4 away');
    final client = MockClient((_) async => json({'status': 'fail', 'message': 'Pallet 4 is already stored', 'code': 'BAD_REQUEST'}, 400));
    final service = Service(DeviceSettings.inMemory(), client: client, queue: queue);
    expect(await service.flushQueue(), 0);
    expect(queue.isEmpty, isTrue);
    expect(queue.failures.single, 'Put pallet 4 away: Pallet 4 is already stored');
  });

  test('A saved login is restored while the server accepts it', () async {
    final tokens = MemoryTokenStore()..token = 'saved';
    var status = 200;
    final client = MockClient((request) async {
      expect(request.headers['Cookie'], 'token=saved');
      return json({}, status);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, tokens: tokens);
    expect(await service.restoreLogin(), isTrue);
    expect(service.token, 'saved');

    status = 401;
    expect(await service.restoreLogin(), isFalse);
    expect(tokens.token, isNull, reason: 'a rejected token is forgotten');
  });

  test('An expired access token is refreshed and the call sent again', () async {
    final tokens = MemoryTokenStore();
    final calls = <String>[];
    final client = MockClient((request) async {
      calls.add('${request.url.path} ${request.headers['Cookie']}');
      if (request.url.path == '/api/auth/refresh') {
        expect(jsonDecode(request.body), {'refreshToken': 'r1'});
        return json({'status': 'success', 'token': 'new', 'refreshToken': 'r2', 'user': {}, 'permissions': [], 'tenant': 'default', 'expiresIn': 300});
      }
      return request.headers['Cookie'] == 'token=new' ? json({'ok': true}) : json({'message': 'Invalid token'}, 401);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, tokens: tokens);
    service.token = 'old';
    service.refreshToken = 'r1';
    expect(await service.sendOrQueue('PUT', '/api/pallets/4/putaway', body: {}, description: 'Put away'), {'ok': true});
    expect(calls, ['/api/pallets/4/putaway token=old', '/api/auth/refresh token=old', '/api/pallets/4/putaway token=new']);
    expect((tokens.token, tokens.refreshToken), ('new', 'r2'), reason: 'the new pair is saved');
  });

  test('A queue sent after the session ended is kept for the next sign-in', () async {
    final queue = OfflineQueue.inMemory();
    await queue.add(method: 'PUT', path: '/api/pallets/4/putaway', body: '{}', description: 'Put pallet 4 away');
    final client = MockClient((_) async => json({'message': 'Sign in again'}, 401));
    final service = Service(DeviceSettings.inMemory(), client: client, queue: queue);
    service.refreshToken = 'revoked';
    expect(await service.flushQueue(), 0);
    expect(queue.items.length, 1);
    expect(queue.failures, isEmpty);
  });

  test('Badge logins name the organization', () async {
    final client = MockClient((request) async {
      expect(request.headers['X-Tenant'], 'acme');
      return json({'status': 'fail', 'message': 'Invalid badge or PIN', 'code': 'BAD_REQUEST'}, 400);
    });
    final service = Service(DeviceSettings.inMemory(tenant: 'acme'), client: client);
    expect(service.loginByPinA('badge', '1234'), throwsException);
  });

  testWidgets('Get next task shows the task and skips to the next', (tester) async {
    final requests = <String>[];
    var skipped = false;
    final client = MockClient((request) async {
      requests.add('${request.method} ${request.url.path}?${request.url.query}');
      if (request.method == 'PUT' && request.url.path == '/api/tasks/41/skip') {
        skipped = true;
        return json({});
      }
      if (skipped) return http.Response('', 204);
      return json({'kind': 'COUNT', 'key': 'COUNT:41', 'status': 'ASSIGNED', 'taskId': 41, 'title': 'Count Fresh Veggies', 'detail': 'Due today',
        'location': 'Fresh Veggies', 'countId': 1});
    });
    final service = Service(DeviceSettings.inMemory(), client: client);
    await tester.pumpWidget(MaterialApp(home: NextTaskScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    expect(find.text('Count Fresh Veggies'), findsOneWidget);

    await tester.tap(find.text('Skip'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('noTask')), findsOneWidget);
    expect(requests, ['GET /api/mobile/tasks/next?warehouseId=1', 'PUT /api/tasks/41/skip?', 'GET /api/mobile/tasks/next?warehouseId=1']);
  });

  testWidgets('A pick checks the scans, then confirms through the offline queue', (tester) async {
    var online = true;
    final sent = <String, Object?>{};
    final client = MockClient((request) async {
      if (request.method == 'GET' && request.url.path == '/api/tasks/7') {
        return json({
          'id': 7, 'warehouseId': 1, 'kind': 'PICK', 'status': 'ASSIGNED', 'priority': 3, 'held': false, 'late': false, 'title': 'Pick 12 x 1000-1000-01',
          'events': [],
          'pick': {
            'id': 7, 'warehouseId': 1, 'status': 'ASSIGNED', 'priority': 3, 'pickId': 70, 'loadId': 5, 'sku': '1000-1000-01', 'qty': 12,
            'qtyDisplay': '12 CS', 'lotId': 30, 'lotScanCode': 'LOT-A', 'storageName': 'Fresh Veggies', 'storageScanCode': 'LOC-1',
          },
        });
      }
      if (!online) throw const SocketException('no network');
      sent[request.url.path] = request.body.isEmpty ? null : jsonDecode(request.body);
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: PickScreen(service: service, taskId: 7)));
    await tester.pumpAndSettle();
    expect(find.text('Pick 12 CS x 1000-1000-01'), findsOneWidget);
    expect(sent.keys, contains('/api/tasks/7/start'));

    await tester.enterText(find.byKey(const Key('scanLocation')), 'LOC-9');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pump();
    expect(find.textContaining('Wrong location'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('scanLocation')), 'loc-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pump();

    await tester.enterText(find.byKey(const Key('scanItem')), 'LOT-B');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pump();
    expect(find.textContaining('Wrong item'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('scanItem')), 'LOT-A');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pump();

    online = false;
    await tester.enterText(find.byKey(const Key('scanPallet')), 'OUT-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(find.textContaining('Saved offline'), findsOneWidget);
    expect(find.text('Next task'), findsOneWidget);
    final queued = service.queue.items.single;
    expect((queued.method, queued.path), ('PUT', '/api/tasks/7/confirm'));
    expect(jsonDecode(queued.body!), {'locationScan': 'loc-1', 'itemScan': 'LOT-A', 'qty': 12, 'toScanCode': 'OUT-1'});

    online = true;
    expect(await service.flushQueue(), 1);
    expect(sent['/api/tasks/7/confirm'], isNotNull);
  });

  test('A short pick is sent with what was found', () async {
    final client = MockClient((request) async {
      expect(jsonDecode(request.body), {'locationScan': 'LOC-1', 'qty': 4, 'reason': 'Damaged', 'toScanCode': 'OUT-1', 'recount': true});
      return json({
        'task': {'id': 7, 'warehouseId': 1, 'status': 'SHORT', 'priority': 3, 'pickId': 70, 'loadId': 5, 'sku': 'S', 'qty': 4, 'lotId': 30},
        'foundQty': 4, 'shortQty': 8, 'reallocated': [], 'stillShort': 8,
      });
    });
    final service = Service(DeviceSettings.inMemory(), client: client);
    final result = await service.shortPickTask(7, locationScan: 'LOC-1', qty: 4, reason: 'Damaged', toScanCode: 'OUT-1', recount: true);
    expect((result!.task.status, result.stillShort), ('SHORT', 8));
  });

  testWidgets('A batch pick asks for the total into its tote', (tester) async {
    Object? confirmed;
    final client = MockClient((request) async {
      if (request.method == 'GET') {
        return json(pickTask({
          'id': 8, 'warehouseId': 1, 'status': 'ASSIGNED', 'priority': 3, 'pickId': 80, 'loadId': 5, 'sku': 'S', 'qty': 10,
          'lotId': 30, 'lotScanCode': 'LOT-A', 'storageName': 'Fresh Veggies', 'storageScanCode': 'LOC-1',
          'groupId': 8, 'groupQty': 25, 'groupOrders': 2, 'toteScanCode': 'T-1',
        }));
      }
      if (request.url.path.endsWith('/confirm')) confirmed = jsonDecode(request.body);
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: PickScreen(service: service, taskId: 8)));
    await tester.pumpAndSettle();
    expect(find.text('Pick 25 x S'), findsOneWidget);
    expect(find.byKey(const Key('batchNote')), findsOneWidget);
    expect(find.text('Put it in tote T-1'), findsOneWidget);
    for (final (key, value) in [('scanLocation', 'LOC-1'), ('scanItem', 'LOT-A'), ('scanPallet', 'T-1')]) {
      await tester.enterText(find.byKey(Key(key)), value);
      await tester.testTextInput.receiveAction(TextInputAction.go);
      await tester.pumpAndSettle();
    }
    expect(confirmed, {'locationScan': 'LOC-1', 'itemScan': 'LOT-A', 'qty': 25, 'toScanCode': 'T-1'});
  });

  test('Next task passes the zone, and a cluster starts with the scanned totes', () async {
    final requests = <String>[];
    final client = MockClient((request) async {
      requests.add('${request.method} ${request.url}');
      if (request.url.path == '/api/mobile/tasks/next') return http.Response('', 204);
      expect(jsonDecode(request.body), {'warehouseId': 1, 'totes': ['T-1', 'T-2']});
      return json({'waveId': 3, 'waveName': 'PM', 'totes': [{'toteScanCode': 'T-1', 'orderId': 9, 'orderNumber': 'SO-9', 'tasks': 2}]});
    });
    final service = Service(DeviceSettings.inMemory(), client: client);
    expect(await service.nextTask(1, zone: 'CHILL'), isNull);
    final cluster = await service.startCluster(1, ['T-1', 'T-2']);
    expect((cluster.waveName, cluster.totes.single.orderNumber), ('PM', 'SO-9'));
    expect(requests.first, endsWith('/api/mobile/tasks/next?warehouseId=1&zone=CHILL'));
  });

  testWidgets('A pallet needed for an order is cross-docked to its lane', (tester) async {
    var crossDocked = false;
    Object? body;
    final lane = {'id': 9, 'name': 'XD lane 1', 'scanCode': 'XD-1', 'warehouseId': 1, 'capacity': 2, 'occupied': 0};
    final client = MockClient((request) async {
      if (request.method == 'PUT') {
        body = jsonDecode(request.body);
        crossDocked = true;
        return json({'lanePalletId': 5, 'lanePalletScanCode': 'XD-P-1', 'pickIds': [1], 'plan': {}});
      }
      if (request.url.path.endsWith('/putaway')) return json({'id': 3, 'name': 'Fresh Veggies', 'scanCode': 'LOC-1', 'capacity': 4, 'occupied': 0, 'warehouseId': 1});
      return json({
        'id': 4, 'scanCode': 'P-1', 'loadId': 2, 'loadType': 'RECEIVING', 'loadStatus': 'UNLOADING',
        'lots': [{'id': 1, 'sku': 'S', 'itemQty': crossDocked ? 30 : 40, 'status': 'RECEIVED'}],
        'nextStep': crossDocked ? 'PUTAWAY' : 'CROSS_DOCK',
        'crossDock': crossDocked ? null : {'summary': 'Cross-dock 10 to XD lane 1 for order SO-1 (load OUT-5)', 'lane': lane, 'remainder': 30, 'qty': 10, 'moves': []},
      });
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: ReceiveScreen(service: service)));
    await tester.enterText(find.byType(TextField).first, 'P-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(find.text('Cross-dock 10 to XD lane 1 for order SO-1 (load OUT-5)'), findsOneWidget);
    await tester.enterText(find.byType(TextField).last, 'XD-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(body, {'storageScanCode': 'XD-1'});
    expect(find.textContaining('Now put the other 30 away'), findsOneWidget);
    expect(find.textContaining('Put away in Fresh Veggies'), findsOneWidget);
  });

  testWidgets('Stock is adjusted down with a reason that fits', (tester) async {
    Object? body;
    final client = MockClient((request) async {
      if (request.url.path.endsWith('/adjustment-reasons')) {
        return json([
          {'code': 'DAMAGED', 'description': 'Damaged', 'direction': 'OUT', 'requiresApproval': false, 'active': true},
          {'code': 'FOUND', 'description': 'Found stock', 'direction': 'IN', 'requiresApproval': false, 'active': true},
        ]);
      }
      if (request.method == 'POST') {
        body = jsonDecode(request.body);
        return json({
          'id': 7, 'warehouseId': 1, 'lotId': 1, 'sku': 'S', 'qtyBefore': 40, 'qtyDelta': -3, 'qtyAfter': 37, 'reasonCode': 'DAMAGED',
          'status': 'POSTED', 'requestedBy': 2, 'serials': [], 'hasPhoto': false,
        });
      }
      return json({
        'id': 4, 'scanCode': 'P-1', 'loadId': 2, 'loadType': 'RECEIVING', 'loadStatus': 'COMPLETED',
        'lots': [{'id': 1, 'sku': 'S', 'itemQty': 40, 'status': 'STORED'}], 'nextStep': 'NONE',
      });
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: Builder(builder: (context) => Scaffold(
        body: TextButton(onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => AdjustScreen(service: service))), child: const Text('go'))))));
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('palletScan')), 'P-1');
    await tester.tap(find.text('Find'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('qty')), '3');
    await tester.enterText(find.byKey(const Key('serials')), 'A-1\nA-2, A-3\n');
    await tester.tap(find.text('Reason'));
    await tester.pumpAndSettle();
    expect(find.text('Found stock'), findsNothing, reason: 'removing offers only reasons that remove');
    await tester.tap(find.text('Damaged').last);
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(find.text('Adjust'), 100, scrollable: find.byType(Scrollable).first);
    await tester.ensureVisible(find.text('Adjust'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Adjust'));
    await tester.pumpAndSettle();
    expect(body, {'lotId': 1, 'qtyDelta': -3, 'reasonCode': 'DAMAGED', 'serials': ['A-1', 'A-2', 'A-3']});
    expect(find.text('Adjusted S by -3: 37 now'), findsOneWidget);
  });

  testWidgets('An adjustment takes a photo of the damage (KI-79)', (tester) async {
    final photos = <String>[];
    final client = MockClient((request) async {
      if (request.url.path.endsWith('/adjustment-reasons')) {
        return json([{'code': 'DAMAGED', 'description': 'Damaged', 'direction': 'OUT', 'requiresApproval': false, 'active': true}]);
      }
      if (request.url.path.endsWith('/photo')) {
        photos.add('${request.method} ${request.url.path} ${request.headers['Content-Type']} ${request.bodyBytes.length}');
        return json({'id': 7, 'warehouseId': 1, 'lotId': 1, 'sku': 'S', 'qtyBefore': 40, 'qtyDelta': -3, 'qtyAfter': 37, 'reasonCode': 'DAMAGED',
          'status': 'POSTED', 'requestedBy': 2, 'serials': [], 'hasPhoto': true});
      }
      if (request.method == 'POST') {
        return json({'id': 7, 'warehouseId': 1, 'lotId': 1, 'sku': 'S', 'qtyBefore': 40, 'qtyDelta': -3, 'qtyAfter': 37, 'reasonCode': 'DAMAGED',
          'status': 'POSTED', 'requestedBy': 2, 'serials': [], 'hasPhoto': false});
      }
      return json({
        'id': 4, 'scanCode': 'P-1', 'loadId': 2, 'loadType': 'RECEIVING', 'loadStatus': 'COMPLETED',
        'lots': [{'id': 1, 'sku': 'S', 'itemQty': 40, 'status': 'STORED'}], 'nextStep': 'NONE',
      });
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: Builder(builder: (context) => Scaffold(
        body: TextButton(onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => AdjustScreen(service: service, picker: FakePicker()))),
            child: const Text('go'))))));
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('palletScan')), 'P-1');
    await tester.tap(find.text('Find'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('qty')), '3');
    await tester.tap(find.text('Reason'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Damaged').last);
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(find.byKey(const Key('adjustPhoto')), 100, scrollable: find.byType(Scrollable).first);
    await tester.tap(find.byKey(const Key('adjustPhoto')));
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.check_circle), findsOneWidget);
    await tester.scrollUntilVisible(find.text('Adjust'), 100, scrollable: find.byType(Scrollable).first);
    await tester.ensureVisible(find.text('Adjust'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Adjust'));
    await tester.pumpAndSettle();
    expect(photos, ['PUT /api/inventory/adjustments/7/photo image/jpeg 4']);
    expect(find.text('Adjusted S by -3: 37 now'), findsOneWidget);
  });

  testWidgets('A picker\'s zone is remembered on the handheld, per user (KI-74)', (tester) async {
    final zones = <String>[];
    final client = MockClient((request) async {
      zones.add(request.url.queryParameters['zone'] ?? '');
      return http.Response('', 204);
    });
    final settings = DeviceSettings.inMemory();
    final service = Service(settings, client: client, queue: OfflineQueue.inMemory());
    await service.setToken(tokenFor(2));
    await tester.pumpWidget(MaterialApp(home: NextTaskScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('zoneButton')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('zone')), 'COLD');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();
    // The app opens again: the same worker gets their zone; another worker gets all zones
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(MaterialApp(home: NextTaskScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    expect(find.text('COLD'), findsOneWidget);
    await service.setToken(tokenFor(3));
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(MaterialApp(home: NextTaskScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    expect(zones, ['', 'COLD', 'COLD', '']);
  });

  testWidgets('Picked stock is put back from its outbound pallet (KI-67)', (tester) async {
    final calls = <String>[];
    var allowed = false;
    Map<String, dynamic> pick(int id, String sku, int qty, String status, String pallet) =>
        {'id': id, 'loadId': 9, 'loadLineId': 1, 'lotId': id + 100, 'sku': sku, 'qty': qty, 'status': status, 'palletScanCode': pallet, 'crossDocked': false};
    final client = MockClient((request) async {
      calls.add('${request.method} ${request.url.path}${request.method == 'PUT' ? ' ${request.body}' : ''}');
      if (request.url.path.startsWith('/api/pallets/scan/')) {
        return json({'id': 4, 'scanCode': 'OUT-1', 'loadId': 9, 'loadType': 'SHIPPING', 'loadStatus': 'PICKING', 'lots': [], 'nextStep': 'NONE'});
      }
      if (request.url.path == '/api/loads/9/picks') {
        return json([pick(31, 'JAM-1', 12, 'PICKED', 'OUT-1'), pick(32, 'JAM-2', 5, 'PENDING', 'OUT-1'), pick(33, 'JAM-3', 4, 'PICKED', 'OUT-2')]);
      }
      if (request.url.path.endsWith('/unpick')) {
        if (!allowed) return json({'status': 'fail', 'code': 'FORBIDDEN', 'message': 'Forbidden'}, 403);
        return json(pick(31, 'JAM-1', 12, 'CANCELLED', 'OUT-1'));
      }
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: Builder(builder: (context) => Scaffold(
        body: TextButton(onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => PutBackScreen(service: service))), child: const Text('go'))))));
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('outboundPallet')), 'OUT-1');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    // Only the picked pick on this pallet is offered, and chosen as the only one
    expect(find.byKey(const ValueKey('pick-31')), findsOneWidget);
    expect(find.byKey(const ValueKey('pick-32')), findsNothing);
    expect(find.byKey(const ValueKey('pick-33')), findsNothing);
    await tester.enterText(find.byKey(const Key('backTo')), 'DRY-1');
    await tester.pump();
    await tester.tap(find.text('Put back'));
    await tester.pumpAndSettle();
    expect(find.text('Putting stock back needs a supervisor (manage operations)'), findsOneWidget);

    allowed = true;
    await tester.tap(find.text('Put back'));
    await tester.pumpAndSettle();
    expect(calls.where((c) => c.startsWith('PUT')).last, 'PUT /api/loads/9/picks/31/unpick {"toStorageScanCode":"DRY-1"}');
    expect(find.text('Put 12 × JAM-1 back in DRY-1'), findsOneWidget);
    expect(find.byType(PutBackScreen), findsNothing);
  });

  testWidgets('A QC inspection answers the checklist, and receiving shows the hold', (tester) async {
    Object? body;
    final client = MockClient((request) async {
      if (request.url.path.endsWith('/qc/pending')) {
        expect(request.url.queryParameters['palletId'], '4');
        return json([
          {'holdId': 9, 'lotId': 1, 'sku': 'S', 'qty': 40, 'warehouseId': 1, 'waitingSince': '2026-12-13T08:00:00Z', 'overdue': false,
           'sampleQty': 4, 'checklist': ['Seal intact', 'No mould'], 'onFail': 'HOLD'},
        ]);
      }
      if (request.url.path.endsWith('/putaway')) return json({'id': 8, 'name': 'QC cage', 'scanCode': 'QC-1', 'capacity': 4, 'occupied': 0, 'warehouseId': 1});
      if (request.method == 'POST') {
        body = jsonDecode(request.body);
        return json({'id': 12, 'warehouseId': 1, 'lotId': 1, 'sku': 'S', 'sampleQty': 4, 'results': [], 'result': 'FAIL',
          'inspectedBy': 2, 'inspectedAt': '2026-12-13T09:00:00Z', 'hasPhoto': false});
      }
      return json({
        'id': 4, 'scanCode': 'P-1', 'loadId': 2, 'loadType': 'RECEIVING', 'loadStatus': 'UNLOADING',
        'lots': [{'id': 1, 'sku': 'S', 'itemQty': 40, 'status': 'RECEIVED', 'holds': ['QC_PENDING']}], 'nextStep': 'PUTAWAY',
        'holdNote': 'QC hold: take it to quarantine',
      });
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());

    await tester.pumpWidget(MaterialApp(home: ReceiveScreen(service: service)));
    await tester.enterText(find.byType(TextField).first, 'P-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(find.text('QC hold: take it to quarantine'), findsOneWidget);
    expect(find.textContaining('on hold (qc pending)'), findsOneWidget);

    await tester.pumpWidget(MaterialApp(home: Builder(builder: (context) => Scaffold(
        body: TextButton(onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => InspectScreen(service: service))), child: const Text('go'))))));
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('palletScan')), 'P-1');
    await tester.tap(find.text('Find'));
    await tester.pumpAndSettle();
    expect(find.text('Inspect 4 of 40 S'), findsOneWidget);
    final record = find.widgetWithText(FilledButton, 'Record a pass');
    expect(tester.widget<FilledButton>(record).onPressed, isNull, reason: 'every item must be answered');
    await tester.tap(find.descendant(of: find.byKey(const Key('check-Seal intact')), matching: find.text('Pass')));
    await tester.tap(find.descendant(of: find.byKey(const Key('check-No mould')), matching: find.text('Fail')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Record a fail'));
    await tester.pumpAndSettle();
    expect(body, {
      'lotId': 1,
      'results': [{'item': 'Seal intact', 'passed': true}, {'item': 'No mould', 'passed': false}],
    });
    expect(find.text('S failed QC: it stays on hold'), findsOneWidget);
  });

  testWidgets('Moving part of a lot sends the quantity and the destination', (tester) async {
    Object? body;
    final client = MockClient((request) async {
      if (request.method == 'POST') {
        body = jsonDecode(request.body);
        return json({
          'lots': [{'lotId': 9, 'sku': 'S', 'qty': 15, 'palletId': 5, 'palletScanCode': 'MV-5'}],
          'to': {'id': 2, 'name': 'Cooler B', 'scanCode': 'COOL-B', 'warehouseId': 1, 'spaceType': 'RACK', 'capacity': 2, 'occupied': 1},
        });
      }
      return json({
        'id': 4, 'scanCode': 'P-1', 'loadId': 2, 'loadType': 'RECEIVING', 'loadStatus': 'COMPLETED',
        'lots': [{'id': 1, 'sku': 'S', 'itemQty': 40, 'status': 'STORED'}], 'nextStep': 'NONE',
      });
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: Builder(builder: (context) => Scaffold(
        body: TextButton(onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => MoveScreen(service: service))), child: const Text('go'))))));
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('palletScan')), 'P-1');
    await tester.tap(find.text('Find'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('qty')), '15');
    await tester.enterText(find.byKey(const Key('toScan')), 'COOL-B');
    await tester.pump();
    await tester.tap(find.text('Move'));
    await tester.pumpAndSettle();
    expect(body, {'lotId': 1, 'qty': 15, 'toStorageScanCode': 'COOL-B'});
    expect(find.text('Moved 15 S to Cooler B'), findsOneWidget);
  });

  testWidgets('A move task is claimed and confirmed at the destination scanned', (tester) async {
    Object? confirmed;
    var claimed = false;
    var started = false;
    final move = {'id': 6, 'kind': 'MOVE', 'warehouseId': 1, 'lotId': 1, 'qty': 45, 'sku': 'S', 'palletScanCode': 'P-1',
      'fromStorageName': 'Fresh', 'fromStorageScanCode': 'F-1', 'toStorageName': 'Cooler B', 'toStorageScanCode': 'COOL-B',
      'priority': 2, 'status': 'ASSIGNED'};
    final client = MockClient((request) async {
      if (request.url.path == '/api/mobile/tasks/next') {
        expect(request.url.queryParameters['kinds'], 'MOVE,REPLENISH');
        if (claimed) return http.Response('', 204);
        claimed = true;
        return json({'kind': 'MOVE', 'key': 'MOVE:6', 'status': 'ASSIGNED', 'taskId': 6, 'title': 'Move 45 x S', 'detail': 'From Fresh to Cooler B'});
      }
      if (request.method == 'GET' && request.url.path == '/api/tasks/6') {
        return json({'id': 6, 'warehouseId': 1, 'kind': 'MOVE', 'status': 'ASSIGNED', 'priority': 2, 'held': false, 'late': false, 'title': 'Move 45 x S',
          'events': [], 'move': move});
      }
      if (request.url.path == '/api/tasks/6/start') {
        started = true;
        return json({});
      }
      confirmed = jsonDecode(request.body);
      expect(request.url.path, '/api/tasks/6/confirm');
      return json({'task': {'id': 6}, 'picks': [], 'move': {...move, 'status': 'DONE'}});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: MoveTasksScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    expect(find.text('45 S from pallet P-1'), findsOneWidget);
    expect(find.text('To Cooler B (COOL-B)'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('toScan')), 'COOL-B');
    await tester.pump();
    await tester.tap(find.text('Done'));
    await tester.pumpAndSettle();
    expect(confirmed, {'toStorageScanCode': 'COOL-B'});
    expect(started, isTrue, reason: 'starting is recorded on the task');
    expect(find.text('No move tasks waiting.'), findsOneWidget);
  });

  testWidgets('Building a pallet puts each scanned case on it', (tester) async {
    Object? nested;
    Map<String, dynamic> pallet(List<Map<String, dynamic>> children) =>
        {'id': 5, 'lpn': 'P-LPN', 'containerType': 'PALLET', 'status': 'EMPTY', 'totalQty': 0, 'lots': [], 'children': children};
    final client = MockClient((request) async {
      if (request.url.path.endsWith('/containers/P-LPN')) return json(pallet([]));
      if (request.url.path.endsWith('/containers/C-LPN')) {
        return json({'id': 7, 'lpn': 'C-LPN', 'containerType': 'CASE', 'status': 'INCOMING', 'totalQty': 40, 'lots': [], 'children': []});
      }
      expect(request.url.path, '/api/containers/7/nest');
      nested = jsonDecode(request.body);
      return json(pallet([{'id': 7, 'lpn': 'C-LPN', 'containerType': 'CASE', 'status': 'INCOMING', 'totalQty': 40, 'lots': [], 'children': []}]));
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: BuildPalletScreen(service: service)));
    await tester.enterText(find.byKey(const Key('palletLpn')), 'P-LPN');
    await tester.tap(find.text('Find'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('caseLpn')), 'C-LPN');
    await tester.tap(find.text('Add'));
    await tester.pumpAndSettle();
    expect(nested, {'parentLpn': 'P-LPN'});
    expect(find.text('• C-LPN (case, 40)'), findsOneWidget);
  });

  testWidgets('A serialized pick asks for one serial per unit, refusing repeats', (tester) async {
    Object? confirmed;
    final client = MockClient((request) async {
      if (request.method == 'GET') {
        return json(pickTask({
          'id': 8, 'warehouseId': 1, 'status': 'ASSIGNED', 'priority': 3, 'pickId': 80, 'loadId': 5, 'sku': 'S', 'qty': 2,
          'lotId': 30, 'lotScanCode': 'LOT-A', 'storageName': 'Fresh', 'storageScanCode': 'LOC-1', 'serialTracking': 'FULL',
        }));
      }
      if (request.url.path.endsWith('/confirm')) confirmed = jsonDecode(request.body);
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: PickScreen(service: service, taskId: 8)));
    await tester.pumpAndSettle();
    for (final (key, value) in [('scanLocation', 'LOC-1'), ('scanItem', 'S'), ('scanSerial', 'SN-1'), ('scanSerial', 'SN-1')]) {
      await tester.enterText(find.byKey(Key(key)), value);
      await tester.testTextInput.receiveAction(TextInputAction.go);
      await tester.pump();
    }
    expect(find.text('Serial SN-1 was already scanned'), findsOneWidget);
    expect(find.text('Serials: 1 of 2'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('scanSerial')), 'SN-2');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pump();
    await tester.enterText(find.byKey(const Key('scanPallet')), 'OUT-1');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(confirmed, {'locationScan': 'LOC-1', 'itemScan': 'S', 'qty': 2, 'toScanCode': 'OUT-1', 'serials': ['SN-1', 'SN-2']});
  });

  testWidgets('A kit build is completed at its assembly location', (tester) async {
    Object? sent;
    var done = false;
    Map<String, dynamic> wo(String status) => {
          'id': 4, 'warehouseId': 1, 'direction': 'BUILD', 'kitSku': 'KIT-1', 'bomId': 1, 'qty': 10, 'status': status, 'assemblyStorageId': 9,
          'assemblyName': 'ASM-1', 'assemblyScanCode': 'ASM-1', 'tasksOpen': 0, 'tasksDone': 2,
          'lines': [{'sku': 'S-1', 'needed': 20, 'atAssembly': 20}],
        };
    final client = MockClient((request) async {
      if (request.method == 'PUT') {
        sent = jsonDecode(request.body);
        done = true;
        return json(wo('DONE'));
      }
      expect(request.url.queryParameters['status'], 'BUILDING');
      return json(done ? [] : [wo('BUILDING')]);
    });
    final service = Service(DeviceSettings.inMemory(), client: client);
    await tester.pumpWidget(MaterialApp(home: KitBuildScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Build 10 KIT-1'));
    await tester.pumpAndSettle();
    expect(find.text('S-1: 20 of 20 there'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('assemblyScan')), 'ASM-1');
    await tester.pump();
    await tester.tap(find.text('Complete'));
    await tester.pumpAndSettle();
    expect(sent, {'status': 'DONE', 'assemblyScanCode': 'ASM-1'});
    expect(find.text('Built 10 KIT-1'), findsOneWidget);
    expect(find.text('No kit builds ready.'), findsOneWidget);
  });
}

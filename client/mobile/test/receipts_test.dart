// Group D step D2: counted receipts and unexpected stock on the receive screen (design.md §19.2).

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/api_models.dart' show LotDto;
import 'package:mobile/api_views.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/receive_screen.dart';
import 'package:mobile/service.dart';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

const lots = [
  LotDto(id: 701, sku: 'STRAW', itemQty: 10, status: 'INCOMING'),
  LotDto(id: 702, sku: 'BLUE', itemQty: 20, status: 'INCOMING'),
];

Map<String, dynamic> scanned(String step, String status) => {
      'id': 70, 'scanCode': 'P-70', 'loadId': 7, 'loadType': 'RECEIVING', 'loadStatus': 'UNLOADING', 'nextStep': step,
      'lots': [
        {'id': 701, 'sku': 'STRAW', 'itemQty': 10, 'status': status, 'palletId': 70},
        {'id': 702, 'sku': 'BLUE', 'itemQty': 20, 'status': status, 'palletId': 70},
      ],
    };

void main() {
  test('Counts are whole numbers and damage needs a reason', () {
    var (counts, problem) = readCounts(lots, {
      701: (received: '8', damaged: '', reason: ''),
      702: (received: '18', damaged: '2', reason: ' Crushed '),
    });
    expect(problem, isNull);
    expect([for (final c in counts!) c.toJson()], [
      {'lotId': 701, 'qtyReceived': 8, 'qtyDamaged': 0},
      {'lotId': 702, 'qtyReceived': 18, 'qtyDamaged': 2, 'damageReason': 'Crushed'},
    ]);
    (counts, problem) = readCounts(lots, {702: (received: '18', damaged: '2', reason: '')});
    expect(problem, 'BLUE: say why 2 are damaged');
    (counts, problem) = readCounts(lots, {701: (received: '-1', damaged: '0', reason: '')});
    expect(problem, contains('whole numbers'));
  });

  test('A counted receipt made offline is queued with its counts and replayed once', () async {
    var online = false;
    final sent = <Map<String, dynamic>>[];
    final client = MockClient((request) async {
      if (!online) throw const SocketException('no network');
      sent.add(jsonDecode(request.body) as Map<String, dynamic>);
      return json({'id': 70, 'message': 'Received 3 lots'});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    final message = await service.receivePallet(7, 70, counts: [lotCount(lotId: 701, received: 8, damaged: 2, damageReason: 'Wet')]);
    expect(message, contains('offline'));
    final queued = service.queue.items.single;
    expect((queued.method, queued.path, queued.description), ('PUT', '/api/loads/7/receive/70', 'Receive pallet 70 of load 7 (counted)'));
    expect(jsonDecode(queued.body!), {
      'lots': [
        {'lotId': 701, 'qtyReceived': 8, 'qtyDamaged': 2, 'damageReason': 'Wet'}
      ]
    });
    online = true;
    expect(await service.flushQueue(), 1);
    expect(sent.single['lots'][0]['qtyReceived'], 8);
    expect(service.queue.isEmpty, isTrue);

    // Unexpected stock goes the same way
    online = false;
    expect(await service.receiveExtra(7, sku: ' STRAW ', qty: 3, lotCode: ''), isNull);
    expect(jsonDecode(service.queue.items.single.body!), {'sku': 'STRAW', 'qty': 3});
  });

  testWidgets('"Quantity differs" sends the counts; "Unexpected item" records stock not on the ASN', (tester) async {
    final requests = <http.Request>[];
    var received = false;
    final client = MockClient((request) async {
      requests.add(request);
      if (request.url.path == '/api/pallets/scan/P-70') return json(scanned(received ? 'PUTAWAY' : 'RECEIVE', received ? 'RECEIVED' : 'INCOMING'));
      if (request.url.path == '/api/pallets/70/putaway') return json({'id': 1, 'name': 'A1', 'scanCode': 'A1', 'capacity': 2, 'occupied': 0, 'warehouseId': 1});
      if (request.url.path == '/api/loads/7/receive/70') {
        received = true;
        return json({'id': 70, 'message': 'Received 3 lots'});
      }
      if (request.url.path == '/api/loads/7/extras') return json({'id': 1, 'palletId': 71, 'palletScanCode': 'X-7-1', 'lotId': 703});
      return json({}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    // Tall enough that the whole form is built (the screen is a lazy list).
    tester.view.physicalSize = const Size(800, 3200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(home: ReceiveScreen(service: service)));
    await tester.enterText(find.byType(TextField).first, 'P-70');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(find.text('Receive pallet'), findsOneWidget);
    expect(find.byKey(const Key('received-701')), findsNothing);

    await tester.tap(find.byKey(const Key('differs')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('received-701')), '8');
    await tester.enterText(find.byKey(const Key('damaged-702')), '2');
    await tester.enterText(find.byKey(const Key('received-702')), '18');
    await tester.ensureVisible(find.text('Receive pallet'));
    await tester.tap(find.text('Receive pallet'));
    await tester.pumpAndSettle();
    expect(find.text('BLUE: say why 2 are damaged'), findsOneWidget);
    expect(requests.where((r) => r.method == 'PUT'), isEmpty);

    await tester.enterText(find.byKey(const Key('reason-702')), 'Crushed');
    await tester.ensureVisible(find.text('Receive pallet'));
    await tester.tap(find.text('Receive pallet'));
    await tester.pumpAndSettle();
    final put = requests.firstWhere((r) => r.method == 'PUT');
    expect(jsonDecode(put.body), {
      'lots': [
        {'lotId': 701, 'qtyReceived': 8, 'qtyDamaged': 0},
        {'lotId': 702, 'qtyReceived': 18, 'qtyDamaged': 2, 'damageReason': 'Crushed'},
      ]
    });
    expect(find.text('Received 3 lots'), findsOneWidget);

    await tester.ensureVisible(find.byKey(const Key('unexpected')));
    await tester.tap(find.byKey(const Key('unexpected')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('extraSku')), 'STRAW');
    await tester.enterText(find.byKey(const Key('extraQty')), '3');
    await tester.ensureVisible(find.text('Record unexpected item'));
    await tester.tap(find.text('Record unexpected item'));
    await tester.pumpAndSettle();
    expect(jsonDecode(requests.firstWhere((r) => r.url.path == '/api/loads/7/extras').body), {'sku': 'STRAW', 'qty': 3});
    expect(find.textContaining('received onto pallet X-7-1'), findsOneWidget);
  });
}

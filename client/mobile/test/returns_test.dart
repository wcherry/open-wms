// Group C: returns receiving and disposition on the handheld, and the recall scan message (design.md §18).

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/api_models.dart' show ReturnPending;
import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/move_screen.dart';
import 'package:mobile/screens/return_disposition_screen.dart';
import 'package:mobile/screens/return_receive_screen.dart';
import 'package:mobile/service.dart';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

final rma = {
  'id': 2, 'rmaNumber': 'RMA-00002', 'rmaType': 'CUSTOMER', 'status': 'OPEN', 'customerName': 'Fresh Mart', 'warehouseId': 1,
  'qtyAuthorized': 10, 'qtyReceived': 0, 'qtyDecided': 0, 'qtyOriginUnknown': 0, 'unauthorized': false, 'receipts': [],
  'lines': [
    {'id': 21, 'lineNumber': 1, 'sku': 'STRAW', 'qtyAuthorized': 10, 'qtyReceived': 0, 'qtyDecided': 0, 'returnReason': 'DAMAGED', 'serialTracking': 'NONE', 'serials': []},
  ],
};

final pending = {
  'lotId': 31, 'receiptId': 5, 'holdId': 9, 'rmaId': 2, 'rmaNumber': 'RMA-00002', 'rmaType': 'CUSTOMER', 'sku': 'STRAW', 'qty': 10, 'lineNumber': 1,
  'returnReason': 'DAMAGED', 'condition': 'OPENED', 'receivedAt': '2026-12-20T10:00:00Z', 'overdue': false, 'canRestock': true, 'originUnknown': false,
  'gradedSkus': ['STRAW-B'], 'checklist': ['Packaging intact'], 'serials': [], 'warehouseId': 1, 'palletScanCode': 'RMA-P-1',
};

void tall(WidgetTester tester) {
  tester.view.physicalSize = const Size(800, 3200);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
}

void main() {
  testWidgets('An RMA is found by its label and counted in with a condition', (tester) async {
    final requests = <http.Request>[];
    final client = MockClient((request) async {
      requests.add(request);
      if (request.url.path == '/api/rmas/lookup') return json([rma]);
      if (request.url.path == '/api/rmas/2/receipts') return json({'rma': {...rma, 'status': 'RECEIVED'}, 'receiptIds': [5]});
      return json({}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    tall(tester);
    await tester.pumpWidget(MaterialApp(home: Scaffold(body: Builder(builder: (context) => TextButton(
        onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => ReturnReceiveScreen(service: service))), child: const Text('go'))))));
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('rmaScan')), 'RMA-00002');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(requests.first.url.queryParameters, {'code': 'RMA-00002', 'warehouseId': '1'});
    expect(find.text('RMA-00002 · Fresh Mart'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('qty-21')), '10');
    await tester.tap(find.text('Receive'));
    await tester.pumpAndSettle();
    expect(find.text('STRAW: choose its condition'), findsOneWidget);
    await tester.tap(find.byKey(const Key('condition-21-OPENED')));
    await tester.enterText(find.byKey(const Key('returnsLocation')), 'RET-1');
    await tester.tap(find.text('Receive'));
    await tester.pumpAndSettle();
    final post = requests.firstWhere((r) => r.method == 'POST');
    expect(jsonDecode(post.body), {
      'lines': [
        {'rmaLineId': 21, 'qty': 10, 'condition': 'OPENED', 'toStorageScanCode': 'RET-1'}
      ]
    });
    expect(find.textContaining('1 lots wait for a disposition'), findsOneWidget);
  });

  testWidgets('A parcel with no RMA is refused with a note', (tester) async {
    final requests = <http.Request>[];
    final client = MockClient((request) async {
      requests.add(request);
      return json({'arrival': {'id': 1}});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: ReturnReceiveScreen(service: service, warehouseId: 3)));
    await tester.enterText(find.byKey(const Key('rmaScan')), 'SO-77');
    await tester.tap(find.byKey(const Key('noRma')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('refuse')));
    await tester.pumpAndSettle();
    expect(find.text('Say what arrived'), findsOneWidget);
    await tester.enterText(find.byKey(const Key('noRmaNote')), 'Two boxes of berries');
    await tester.tap(find.byKey(const Key('refuse')));
    await tester.pumpAndSettle();
    expect(jsonDecode(requests.single.body), {'warehouseId': 3, 'note': 'Two boxes of berries', 'decision': 'REFUSE', 'orderNumber': 'SO-77'});
  });

  testWidgets('A returned lot is split into a regraded restock and a scrap', (tester) async {
    final requests = <http.Request>[];
    final client = MockClient((request) async {
      requests.add(request);
      if (request.url.path == '/api/returns/pending') return json([pending]);
      if (request.url.path == '/api/returns/dispositions') {
        return json({'dispositions': [], 'adjustments': [], 'rmaClosed': true, 'putaway': [{'lotId': 31, 'storageId': 4, 'storageName': 'Cooler A', 'scanCode': 'CA'}]});
      }
      return json({}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    tall(tester);
    await tester.pumpWidget(MaterialApp(home: ReturnDispositionScreen(service: service)));
    await tester.enterText(find.byKey(const Key('palletScan')), 'RMA-P-1');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(requests.first.url.queryParameters, {'pallet': 'RMA-P-1'});
    expect(find.text('10 STRAW from RMA-00002'), findsOneWidget);

    await tester.tap(find.text('Pass'));
    await tester.enterText(find.byKey(const Key('partQty-0')), '6');
    await tester.tap(find.byKey(const Key('disposition-0-RESTOCK')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('graded-0-STRAW-B')));
    await tester.tap(find.byKey(const Key('split')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('partQty-1')), '5');
    await tester.tap(find.byKey(const Key('disposition-1-DISPOSE')));
    await tester.tap(find.text('Record disposition'));
    await tester.pumpAndSettle();
    expect(find.text('The parts add up to 11, more than 10'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('partQty-1')), '4');
    await tester.tap(find.text('Record disposition'));
    await tester.pumpAndSettle();
    expect(jsonDecode(requests.last.body), {
      'lotId': 31,
      'lines': [
        {'qty': 6, 'disposition': 'RESTOCK', 'gradedSku': 'STRAW-B'},
        {'qty': 4, 'disposition': 'DISPOSE'},
      ],
      'checklist': [
        {'item': 'Packaging intact', 'passed': true}
      ],
    });
  });

  test('A disposition made offline is queued and replayed once with its request id', () async {
    var online = false;
    final ids = <String?>[];
    final client = MockClient((request) async {
      if (!online) throw const SocketException('no network');
      ids.add(request.headers['X-Client-Request-Id']);
      return json({'dispositions': [], 'adjustments': [], 'rmaClosed': false, 'putaway': []});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    final lot = ReturnPending.fromJson(pending);
    expect(await service.decideReturn(lot, [{'qty': 10, 'disposition': 'QUARANTINE'}], {'Packaging intact': false}), isNull);
    final queued = service.queue.items.single;
    expect((queued.method, queued.path, queued.description), ('POST', '/api/returns/dispositions', 'Decide 10 STRAW from RMA-00002'));
    online = true;
    expect(await service.flushQueue(), 1);
    expect(ids.single, queued.id);
    expect(service.queue.isEmpty, isTrue);
  });

  testWidgets('Choosing a recalled lot to move says it may only go to quarantine', (tester) async {
    final client = MockClient((request) async {
      if (request.url.path == '/api/pallets/scan/P-9') {
        return json({'id': 9, 'scanCode': 'P-9', 'loadId': 4, 'loadType': 'RECEIVING', 'loadStatus': 'COMPLETED', 'nextStep': 'NONE', 'lots': [{'id': 90, 'sku': 'STRAW', 'itemQty': 5, 'status': 'STORED', 'palletId': 9}]});
      }
      if (request.url.path == '/api/lots/90/recalls') {
        return json([{'id': 1, 'recallNumber': 'RCL-00001', 'sku': 'STRAW', 'severity': 'CLASS_I', 'status': 'RECOVERING', 'source': 'VENDOR', 'reason': 'Listeria',
          'disposition': 'QUARANTINE', 'warehouseId': 0, 'scopes': [], 'customers': []}]);
      }
      return json({}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: MoveScreen(service: service)));
    await tester.enterText(find.byType(TextField).first, 'P-9');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('recallWarning')), findsOneWidget);
    expect(find.textContaining('RCL-00001'), findsOneWidget);
  });
}

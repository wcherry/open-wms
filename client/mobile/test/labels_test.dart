// Group D step D4: labelling a pallet that arrived without a usable bar code (design.md §19.4).

import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/receive_screen.dart';
import 'package:mobile/service.dart';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

const lpn = '106141410000000427';

Map<String, dynamic> label(int pallet, String code, {String? replaced}) => {
      'palletId': pallet, 'loadId': 7, 'warehouseId': 3, 'containerType': 'PALLET', 'lpn': code, 'sscc': code, 'format': 'GS1_128',
      'barcodes': [
        {'data': '00$code', 'text': '(00) $code', 'gs1': true}
      ],
      'sku': 'STRAW', 'qty': 48, 'qtyDisplay': '4 LY', 'lines': [], 'replacedCode': replaced,
      'message': replaced == null ? 'Pallet labelled $code' : 'Pallet $replaced relabelled $code',
    };

Map<String, dynamic> scanned(int id, String code, String step) => {
      'id': id, 'scanCode': code, 'loadId': 7, 'loadType': 'RECEIVING', 'loadStatus': 'AT_DOCK', 'nextStep': step,
      'lots': [
        {'id': 701, 'sku': 'STRAW', 'itemQty': 48, 'status': step == 'RECEIVE' ? 'INCOMING' : 'RECEIVED', 'palletId': id}
      ],
    };

void main() {
  testWidgets('A pallet without a bar code is chosen, labelled and received in one pass', (tester) async {
    final requests = <http.Request>[];
    var received = false;
    final client = MockClient((request) async {
      requests.add(request);
      final path = request.url.path;
      if (path == '/api/mobile/receiving/open-pallets') {
        expect(request.url.queryParameters['warehouseId'], '3');
        return json([
          {
            'loadId': 7, 'referenceNumber': 'PO-7', 'status': 'AT_DOCK', 'dockName': '#1',
            'pallets': [
              {'palletId': 42, 'loadId': 7, 'scanCode': null, 'contents': '48 × STRAW', 'units': 48},
              {'palletId': 43, 'loadId': 7, 'scanCode': 'VEND-9', 'contents': '10 × BLUE', 'units': 10},
            ],
          }
        ]);
      }
      if (path == '/api/loads/7/pallets/42/label') return json(label(42, lpn));
      if (path == '/api/pallets/scan/$lpn') return json(scanned(42, lpn, received ? 'PUTAWAY' : 'RECEIVE'));
      if (path == '/api/pallets/42/putaway') return json({'id': 1, 'name': 'A1', 'scanCode': 'A1', 'capacity': 2, 'occupied': 0, 'warehouseId': 1});
      if (path == '/api/loads/7/receive/42') {
        received = true;
        return json({'id': 42, 'message': 'Received 1 lots'});
      }
      return json({}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    tester.view.physicalSize = const Size(800, 3200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(home: ReceiveScreen(service: service, warehouseId: 3)));

    await tester.tap(find.byKey(const Key('noLabel')));
    await tester.pumpAndSettle();
    expect(find.text('PO-7 · dock #1'), findsNWidgets(2));
    expect(find.text('48 × STRAW · no code'), findsOneWidget);
    expect(find.text('10 × BLUE · code VEND-9'), findsOneWidget);
    await tester.tap(find.byKey(const Key('label-42')));
    await tester.pumpAndSettle();

    final post = requests.firstWhere((r) => r.method == 'POST');
    expect(post.url.path, '/api/loads/7/pallets/42/label');
    expect(jsonDecode(post.body), {'replace': true});
    // The new LPN is shown and the pallet is ready to receive, as if it had been scanned
    expect(find.byKey(const Key('newLpn')), findsOneWidget);
    expect(find.text(lpn), findsWidgets);
    expect(find.text('Pallet labelled $lpn'), findsOneWidget);
    expect(find.byKey(const Key('noLabel')), findsNothing);
    await tester.tap(find.text('Receive pallet'));
    await tester.pumpAndSettle();
    expect(requests.any((r) => r.method == 'PUT' && r.url.path == '/api/loads/7/receive/42'), isTrue);
    expect(find.text('Received 1 lots'), findsOneWidget);
  });

  testWidgets('An unexpected item is labelled from its new pallet', (tester) async {
    final requests = <http.Request>[];
    final client = MockClient((request) async {
      requests.add(request);
      final path = request.url.path;
      if (path == '/api/pallets/scan/P-70') return json(scanned(70, 'P-70', 'RECEIVE'));
      if (path == '/api/loads/7/extras') return json({'id': 1, 'palletId': 71, 'palletScanCode': 'X-7-1', 'lotId': 703});
      if (path == '/api/loads/7/pallets/71/label') return json(label(71, lpn, replaced: 'X-7-1'));
      if (path == '/api/pallets/scan/$lpn') return json(scanned(71, lpn, 'PUTAWAY'));
      if (path == '/api/pallets/71/putaway') return json({'id': 1, 'name': 'A1', 'scanCode': 'A1', 'capacity': 2, 'occupied': 0, 'warehouseId': 1});
      return json({}, 404);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    tester.view.physicalSize = const Size(800, 3200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(home: ReceiveScreen(service: service)));
    await tester.enterText(find.byType(TextField).first, 'P-70');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('unexpected')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('extraSku')), 'STRAW');
    await tester.enterText(find.byKey(const Key('extraQty')), '24');
    await tester.tap(find.text('Record unexpected item'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('labelExtra')));
    await tester.pumpAndSettle();
    expect(requests.any((r) => r.method == 'POST' && r.url.path == '/api/loads/7/pallets/71/label'), isTrue);
    expect(find.text('Pallet X-7-1 relabelled $lpn'), findsOneWidget);
    expect(find.textContaining('Put away in A1'), findsOneWidget);
  });
}

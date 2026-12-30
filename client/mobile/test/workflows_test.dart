import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/api_models.dart' show ScannedPallet;
import 'package:mobile/api_views.dart';
import 'package:mobile/screens/receive_screen.dart';
import 'package:mobile/screens/report_issue_screen.dart';
import 'package:mobile/service.dart';

void main() {
  test('A scanned pallet is read with its lots, next step and location', () {
    final pallet = ScannedPallet.fromJson({
      'id': 12,
      'scanCode': 'DEMO-R-0001',
      'loadId': 9,
      'warehouseId': 1,
      'loadType': 'RECEIVING',
      'loadStatus': 'UNLOADING',
      'nextStep': 'PUTAWAY',
      'lots': [
        {'id': 30, 'sku': '1000-1000-01', 'itemQty': 40, 'status': 'RECEIVED', 'palletId': 12},
      ],
      'storage': null,
    });
    expect(pallet.step, PalletStep.putaway);
    expect(pallet.lots.single.itemQty, 40);
    expect(pallet.storage, isNull);

    final stored = ScannedPallet.fromJson({
      'id': 12, 'scanCode': 'P', 'loadId': 9, 'loadType': 'RECEIVING', 'loadStatus': 'COMPLETED', 'nextStep': 'NONE', 'lots': [],
      'storage': {'id': 1, 'name': 'Fresh Veggies', 'scanCode': '123-123-123', 'capacity': 4, 'occupied': 3, 'temperature': 36, 'warehouseId': 1},
    });
    expect(stored.step, PalletStep.none);
    expect(stored.lots, isEmpty);
    expect(stored.storage!.temperature, 36.0);
  });

  test('Photos are sent with their content type', () {
    expect(photoContentType('IMG_1.PNG'), 'image/png');
    expect(photoContentType('a.webp'), 'image/webp');
    expect(photoContentType('photo.heic'), 'image/jpeg');
  });

  testWidgets('The receive and report screens start empty', (tester) async {
    final service = Service(DeviceSettings.inMemory());
    await tester.pumpWidget(MaterialApp(home: ReceiveScreen(service: service)));
    expect(find.text('Pallet'), findsOneWidget);
    expect(find.text('Receive pallet'), findsNothing);

    await tester.pumpWidget(MaterialApp(home: ReportIssueScreen(service: service)));
    final report = find.widgetWithText(FilledButton, 'Report');
    expect(tester.widget<FilledButton>(report).onPressed, isNull, reason: 'nothing to report yet');
    await tester.enterText(find.byType(TextField), 'Forklift 2 leaks oil');
    await tester.pump();
    expect(tester.widget<FilledButton>(report).onPressed, isNotNull);
  });
}
